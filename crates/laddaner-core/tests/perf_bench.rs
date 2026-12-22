use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laddaner_core::boundary::BT_PROTOCOL;
use laddaner_core::{Config, ProtectionConfig, TorrentEngine, TorrentMeta, TorrentStatus};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::sleep;

async fn spawn_simulated_seeder(
    payload: Arc<Vec<u8>>,
    piece_len: usize,
    info_hash: [u8; 20],
    rtt: Duration,
    per_block_delay: Duration,
) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let total_pieces = payload.len().div_ceil(piece_len);

    tokio::spawn(async move {
        let Ok((sock, _)) = listener.accept().await else {
            return;
        };
        let _ = sock.set_nodelay(true);
        let (mut reader, mut writer) = sock.into_split();

        let mut hs = [0u8; 68];
        if reader.read_exact(&mut hs).await.is_err() {
            return;
        }
        let mut reply = [0u8; 68];
        reply[..20].copy_from_slice(BT_PROTOCOL);
        reply[28..48].copy_from_slice(&info_hash);
        reply[48..68].copy_from_slice(b"-BENCHSEED-000000001");
        if writer.write_all(&reply).await.is_err() {
            return;
        }
        let bf_len = total_pieces.div_ceil(8);
        let mut bf = Vec::with_capacity(5 + bf_len);
        bf.extend_from_slice(&((1 + bf_len) as u32).to_be_bytes());
        bf.push(5);
        bf.resize(5 + bf_len, 0xFF);
        let _ = writer.write_all(&bf).await;
        let _ = writer.write_all(&[0, 0, 0, 1, 1]).await;

        let (tx, mut rx) = tokio::sync::mpsc::channel::<(Instant, usize, usize, usize)>(4096);
        let payload_w = Arc::clone(&payload);
        let writer_task = tokio::spawn(async move {
            let mut batch = Vec::with_capacity(256 * 1024);
            while let Some((ready_at, idx, begin, req_len)) = rx.recv().await {
                let now = Instant::now();
                if ready_at > now {
                    sleep(ready_at - now).await;
                }
                if !per_block_delay.is_zero() {
                    sleep(per_block_delay).await;
                }
                let start = idx * piece_len + begin;
                if start + req_len > payload_w.len() {
                    continue;
                }
                let block = &payload_w[start..start + req_len];
                let total = (9 + block.len()) as u32;
                batch.clear();
                batch.extend_from_slice(&total.to_be_bytes());
                batch.push(7);
                batch.extend_from_slice(&(idx as u32).to_be_bytes());
                batch.extend_from_slice(&(begin as u32).to_be_bytes());
                batch.extend_from_slice(block);
                if writer.write_all(&batch).await.is_err() {
                    break;
                }
            }
        });

        let mut body = Vec::with_capacity(64);
        loop {
            let mut len_buf = [0u8; 4];
            if reader.read_exact(&mut len_buf).await.is_err() {
                break;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            if len == 0 {
                continue;
            }
            body.resize(len, 0);
            if reader.read_exact(&mut body).await.is_err() {
                break;
            }
            if body[0] == 6 && len == 13 {
                let idx = u32::from_be_bytes(body[1..5].try_into().unwrap()) as usize;
                let begin = u32::from_be_bytes(body[5..9].try_into().unwrap()) as usize;
                let req_len = u32::from_be_bytes(body[9..13].try_into().unwrap()) as usize;
                if tx
                    .send((Instant::now() + rtt, idx, begin, req_len))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        }
        drop(tx);
        let _ = writer_task.await;
    });

    addr
}

fn run_single_bench(
    label: &str,
    payload: Arc<Vec<u8>>,
    piece_len: usize,
    peer_profiles: &[(Duration, Duration)],
) -> (Duration, f64) {
    let dir = std::env::temp_dir().join(format!(
        "laddaner-bench-{label}-{}",
        Instant::now().elapsed().as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let meta = TorrentMeta::build_single_file_fixture(
        "bench.bin",
        &payload,
        piece_len as u64,
        "http://127.0.0.1:9/announce",
    );
    let info_hash = meta.info_hash;
    let cfg = Config {
        download_dir: dir.clone(),
        protection: ProtectionConfig::maximum(),
        ..Default::default()
    };
    let engine = TorrentEngine::start_with_data_dir(&cfg, None).unwrap();
    let rt = Arc::clone(engine.runtime());

    let peers: Vec<SocketAddr> = rt.block_on(async {
        let mut out = Vec::with_capacity(peer_profiles.len());
        for &(rtt, delay) in peer_profiles {
            out.push(
                spawn_simulated_seeder(Arc::clone(&payload), piece_len, info_hash, rtt, delay)
                    .await,
            );
        }
        out
    });

    let selected = meta.default_selected_files();
    let started = Instant::now();
    engine
        .add_torrent_with_peers(meta, dir.clone(), selected, false, true, peers)
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let snap = engine.snapshot();
        if let Some(t) = snap.torrents.first()
            && t.status == TorrentStatus::Completed
        {
            assert_eq!(snap.boundary.outbound_piece_payload_bytes, 0);
            break;
        }
        assert!(Instant::now() < deadline, "{label} timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
    let elapsed = started.elapsed();
    let mb_s = (payload.len() as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64();
    drop(engine);
    let _ = fs::remove_dir_all(&dir);
    (elapsed, mb_s)
}

#[test]
#[ignore]
fn benchmark_engine_throughput() {
    let payload_16m: Arc<Vec<u8>> = Arc::new(
        (0..(16 * 1024 * 1024u32))
            .map(|i| ((i.wrapping_mul(31) + 7) % 251) as u8)
            .collect(),
    );
    let payload_8m: Arc<Vec<u8>> = Arc::new(payload_16m[..(8 * 1024 * 1024)].to_vec());

    let mut rtt_runs = Vec::new();
    for _ in 0..3 {
        rtt_runs.push(run_single_bench(
            "high-rtt",
            Arc::clone(&payload_16m),
            262_144,
            &[(Duration::from_millis(80), Duration::ZERO)],
        ));
    }
    let rtt_avg = rtt_runs.iter().map(|(_, s)| *s).sum::<f64>() / rtt_runs.len() as f64;
    let rtt_ms = rtt_runs.iter().map(|(d, _)| d.as_millis()).collect::<Vec<_>>();
    println!("BENCH high_rtt_80ms_16MiB: avg={rtt_avg:.2} MiB/s times_ms={rtt_ms:?}");

    let mut tail_runs = Vec::new();
    for _ in 0..3 {
        tail_runs.push(run_single_bench(
            "slow-fast-tail",
            Arc::clone(&payload_8m),
            262_144,
            &[
                (Duration::from_millis(150), Duration::from_millis(200)),
                (Duration::from_millis(20), Duration::ZERO),
                (Duration::from_millis(20), Duration::ZERO),
            ],
        ));
    }
    let tail_avg = tail_runs.iter().map(|(_, s)| *s).sum::<f64>() / tail_runs.len() as f64;
    let tail_ms = tail_runs.iter().map(|(d, _)| d.as_millis()).collect::<Vec<_>>();
    println!("BENCH slow_plus_fast_tail_8MiB: avg={tail_avg:.2} MiB/s times_ms={tail_ms:?}");

    let mut burst_runs = Vec::new();
    for _ in 0..3 {
        burst_runs.push(run_single_bench(
            "many-pieces-16MiB",
            Arc::clone(&payload_16m),
            32_768,
            &[
                (Duration::from_millis(5), Duration::ZERO),
                (Duration::from_millis(5), Duration::ZERO),
                (Duration::from_millis(5), Duration::ZERO),
                (Duration::from_millis(5), Duration::ZERO),
            ],
        ));
    }
    let burst_avg = burst_runs.iter().map(|(_, s)| *s).sum::<f64>() / burst_runs.len() as f64;
    let burst_ms = burst_runs.iter().map(|(d, _)| d.as_millis()).collect::<Vec<_>>();
    println!("BENCH many_pieces_512x32KiB_4peers: avg={burst_avg:.2} MiB/s times_ms={burst_ms:?}");
}
