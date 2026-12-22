use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerKey {
    pub info_hash: [u8; 20],
    pub addr: SocketAddr,
}

#[derive(Debug, Clone, Copy)]
pub struct PeerActivity {
    pub connected_at: Instant,
    pub received_bytes: u64,
    pub last_piece_at: Instant,
    pub ewma_bps: f64,
}

const RETRY_COOLDOWN: Duration = Duration::from_secs(30);
const PATIENT_WAIT: Duration = Duration::from_secs(35);
const IMPATIENT_WAIT: Duration = Duration::from_secs(6);
const STALLED_AFTER_PIECE: Duration = Duration::from_secs(18);
const SLOW_WARMUP: Duration = Duration::from_secs(12);
const SLOW_PEER_FLOOR_BPS: f64 = 24.0 * 1024.0;
const FAST_SWARM_THRESHOLD_BPS: f64 = 256.0 * 1024.0;
const PATIENT_SLOTS: usize = 2;

pub fn next_peers(
    by_hash: &BTreeMap<[u8; 20], Vec<PeerKey>>,
    active: &HashSet<PeerKey>,
    attempts: &HashMap<PeerKey, Instant>,
    now: Instant,
    limit: usize,
) -> Vec<PeerKey> {
    let mut queues: Vec<Vec<PeerKey>> = Vec::new();
    for candidates in by_hash.values() {
        let mut pending: Vec<PeerKey> = candidates
            .iter()
            .copied()
            .filter(|peer| {
                !active.contains(peer)
                    && attempts
                        .get(peer)
                        .is_none_or(|&prev| now.saturating_duration_since(prev) > RETRY_COOLDOWN)
            })
            .collect();
        pending.sort_by_key(|peer| (attempts.get(peer).copied(), *peer));
        if !pending.is_empty() {
            queues.push(pending);
        }
    }

    let mut selected = Vec::new();
    while !queues.is_empty() && active.len() + selected.len() < limit {
        let mut remaining = Vec::new();
        for mut queue in queues {
            if active.len() + selected.len() >= limit {
                break;
            }
            selected.push(queue.remove(0));
            if !queue.is_empty() {
                remaining.push(queue);
            }
        }
        queues = remaining;
    }
    selected
}

pub fn idle_peers(
    states: &HashMap<PeerKey, PeerActivity>,
    by_hash: &BTreeMap<[u8; 20], Vec<PeerKey>>,
    active: &HashSet<PeerKey>,
    attempts: &HashMap<PeerKey, Instant>,
    now: Instant,
) -> Vec<PeerKey> {
    let mut stale = Vec::new();
    for (&info_hash, candidates) in by_hash {
        let has_alternatives = candidates.iter().any(|peer| {
            !active.contains(peer)
                && attempts
                    .get(peer)
                    .is_none_or(|&prev| now.saturating_duration_since(prev) > RETRY_COOLDOWN)
        });
        if !has_alternatives {
            continue;
        }

        let mut waiting: Vec<(PeerKey, Instant)> = active
            .iter()
            .copied()
            .filter(|peer| peer.info_hash == info_hash)
            .filter_map(|peer| {
                let st = states.get(&peer)?;
                (st.received_bytes == 0).then_some((peer, st.connected_at))
            })
            .collect();
        waiting.sort_by_key(|&(_, connected)| connected);
        let patient: HashSet<PeerKey> = waiting
            .into_iter()
            .take(PATIENT_SLOTS)
            .map(|(peer, _)| peer)
            .collect();

        let mut active_count = 0usize;
        let mut has_fast_peer = false;
        let mut slow_candidates: Vec<(PeerKey, f64)> = Vec::new();

        for &peer in active {
            if peer.info_hash != info_hash {
                continue;
            }
            active_count += 1;
            let Some(st) = states.get(&peer) else {
                continue;
            };
            if st.ewma_bps >= FAST_SWARM_THRESHOLD_BPS {
                has_fast_peer = true;
            }
            if st.received_bytes == 0 {
                let budget = if patient.contains(&peer) {
                    PATIENT_WAIT
                } else {
                    IMPATIENT_WAIT
                };
                if now.saturating_duration_since(st.connected_at) > budget {
                    stale.push(peer);
                }
            } else if now.saturating_duration_since(st.last_piece_at) > STALLED_AFTER_PIECE {
                stale.push(peer);
            } else if now.saturating_duration_since(st.connected_at) > SLOW_WARMUP
                && st.ewma_bps < SLOW_PEER_FLOOR_BPS
            {
                slow_candidates.push((peer, st.ewma_bps));
            }
        }

        if has_fast_peer && active_count >= 12 && !slow_candidates.is_empty() {
            slow_candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (peer, _) in slow_candidates.into_iter().take(2) {
                stale.push(peer);
            }
        }
    }
    stale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(port: u16) -> PeerKey {
        PeerKey {
            info_hash: [1u8; 20],
            addr: SocketAddr::from(([93, 184, 216, 34], port)),
        }
    }

    #[test]
    fn rotates_idle_peers_while_keeping_two_patient_slots() {
        let now = Instant::now();
        let candidates: Vec<PeerKey> = (1000..1010).map(peer).collect();
        let mut by_hash = BTreeMap::new();
        by_hash.insert([1u8; 20], candidates.clone());

        let active: HashSet<PeerKey> = candidates[..4].iter().copied().collect();
        let mut states = HashMap::new();
        for (i, &p) in candidates[..4].iter().enumerate() {
            states.insert(
                p,
                PeerActivity {
                    connected_at: now - Duration::from_secs(15 + i as u64),
                    received_bytes: 0,
                    last_piece_at: now - Duration::from_secs(15),
                    ewma_bps: 0.0,
                },
            );
        }

        let stale = idle_peers(&states, &by_hash, &active, &HashMap::new(), now);
        assert_eq!(stale.len(), 2);
    }

    #[test]
    fn evicts_slow_tricklers_when_fast_peers_and_alternatives_exist() {
        let now = Instant::now();
        let candidates: Vec<PeerKey> = (2000..2020).map(peer).collect();
        let mut by_hash = BTreeMap::new();
        by_hash.insert([1u8; 20], candidates.clone());

        let active: HashSet<PeerKey> = candidates[..12].iter().copied().collect();
        let mut states = HashMap::new();
        for (i, &p) in candidates[..12].iter().enumerate() {
            let speed = if i < 3 { 4_000.0 } else { 2_000_000.0 };
            states.insert(
                p,
                PeerActivity {
                    connected_at: now - Duration::from_secs(20),
                    received_bytes: 65_536,
                    last_piece_at: now - Duration::from_secs(1),
                    ewma_bps: speed,
                },
            );
        }

        let stale = idle_peers(&states, &by_hash, &active, &HashMap::new(), now);
        assert_eq!(stale.len(), 2);
    }
}
