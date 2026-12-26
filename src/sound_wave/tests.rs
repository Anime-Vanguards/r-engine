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

/// The counts the recording gave for ranges of 64 frames and of 32, and of a 7,327-frame sound
#[test]
fn a_waveform_leaves_out_places_with_no_sample_after_them() {
    let wave = [0.0f32; 7327];
    assert_eq!(sampled(&wave, 44100, 0.1, 0.101_451_25, 64).len(), 63);
    assert_eq!(sampled(&wave, 22050, 0.1, 0.101_451_25, 64).len(), 62);
    assert_eq!(sampled(&wave, 22050, 0.0, 0.332_290_26, 8192).len(), 8191);
    assert_eq!(sampled(&wave, 22050, 0.0, 0.332_290_26, 2).len(), 2);
}
