#[allow(unused_imports)]
use r_engine::sound_wave::WaveInEngine as _;
use super::*;

fn close(got: &[f64], wanted: &[f64]) {
    assert_eq!(got.len(), wanted.len(), "{got:?}");
    assert!(got.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?}, not {wanted:?}");
}

#[test]
fn a_waveform_goes_by_straight_lines_between_samples_and_stops_at_the_last_pair() {
    let wave = [0.0, 0.5, -0.5, 1.0, 0.25, -0.25, 0.75, -1.0];
    close(&sampled(&wave, 8, 0.0, 1.0, 1), &[0.0]);
    close(&sampled(&wave, 8, 0.0, 1.0, 4), &[0.0, -0.5, 0.25, 0.75]);
    close(&sampled(&wave, 8, 0.0, 1.0, 8), &[0.0, 0.5, -0.5, 1.0, 0.25, -0.25, 0.75]);
    close(&sampled(&wave, 8, 0.0, 0.5, 8), &[0.0, 0.25, 0.5, 0.0, -0.5, 0.25]);
    close(&sampled(&wave, 8, 0.25, 1.0, 3), &[-0.5, 0.25, 0.75]);
    close(&sampled(&[2.0, -3.0, 0.0], 3, 0.0, 1.0, 3), &[1.0, -1.0]);
    close(&sampled(&wave, 8, 0.5, 0.5, 4), &[]);
    close(&sampled(&[], 44100, 0.0, 1.0, 3), &[]);
}

#[test]
fn a_blocks_loudness_is_the_rms_of_what_the_mixer_played() {
    let near = |got: f64, wanted: f64| assert!((got - wanted).abs() < 1e-3, "{got}, not {wanted}");
    // a level sound at any speed, with half a block of silence before it starts and after it ends
    let level = vec![0.5f32; 48_000];
    for speed in [0.5, 1.0, 2.0] {
        near(block_rms(&level, 48_000, 0.5, speed, None), 0.5);
        near(block_rms(&level, 48_000, BLOCK_SECONDS * speed * 0.5, speed, None), 0.5 * 0.5f64.sqrt());
    }
    near(block_rms(&level, 48_000, 1.0 + BLOCK_SECONDS * 0.5, 1.0, None), 0.5 * 0.5f64.sqrt());
    // at half the rate every other place lies between two samples: 1, 0.5, 0, -0.5, -1, -0.5, 0, 0.5
    let wave: Vec<f32> = (0..24_000).map(|i| [1.0, 0.0, -1.0, 0.0][i % 4]).collect();
    near(block_rms(&wave, 24_000, 0.5, 1.0, None), 0.375f64.sqrt());
    // round a loop: the block's first half is the loop's end, its second half the loop's start
    let two: Vec<f32> = (0..48_000).map(|i| if i < 24_000 { 0.2 } else { 0.8 }).collect();
    near(block_rms(&two, 48_000, BLOCK_SECONDS * 0.5, 1.0, Some((0.0, 1.0))), ((0.04 + 0.64) / 2.0f64).sqrt());
}

/// Decoded a tenth of a second at a time, the samples are those of the whole file, and no more than a packet past what was asked
/// for is there
#[test]
fn a_wave_decoded_as_it_plays_is_the_whole_one() {
    for name in ["odd_48k_stereo.ogg", "two_44k_mono.ogg", "lame_cbr_44k_stereo.mp3"] {
        let bytes = std::fs::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/sounds").join(name)).unwrap();
        let (whole, rate) = mono(bytes.clone()).unwrap();
        let mut wave = Wave::open(bytes).unwrap();
        assert_eq!((wave.samples.len(), wave.rate), (0, rate), "{name}");
        let tenth = rate as usize / 10;
        for tenths in 1..=whole.len() / tenth {
            wave.decode_to(tenth * tenths).unwrap();
            assert!((tenth * tenths..tenth * tenths + 8192).contains(&wave.samples.len()), "{name}: {} samples", wave.samples.len());
        }
        wave.decode_to(usize::MAX).unwrap();
        assert!(wave.samples == whole, "{name}: {} samples, not {}", wave.samples.len(), whole.len());
    }
}

/// The counts the recording gave for ranges of 64 frames and of 32, and of a 7,327-frame sound
#[test]
fn a_waveform_leaves_out_places_with_no_sample_after_them() {
    let wave = [0.0f32; 7327];
    assert_eq!(sampled(&wave, 44100, 0.1, 0.101_451_25, 64).len(), 63);
    assert_eq!(sampled(&wave, 22050, 0.1, 0.101_451_25, 64).len(), 62);
    assert_eq!(sampled(&wave, 22050, 0.0, 0.332_290_26, 8192).len(), 8191);
    assert_eq!(sampled(&wave, 22050, 0.0, 0.332_290_26, 2).len(), 2);
}
