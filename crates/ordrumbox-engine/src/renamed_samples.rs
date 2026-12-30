//! The shipped samples whose file has another name since an earlier release:
//! a track, a song or a kit saved then still finds them.

/// The former path of each and the one it has now.
const RENAMED: [(&str, &str); 2] = [("8bits/cow.wav", "8bits/cow-c5.wav"), ("electro/cow.wav", "electro/cow-c5.wav")];

/// The path the sample once at `path` has now; `None` when it was not renamed.
#[must_use]
pub fn renamed_path(path: &str) -> Option<&'static str> {
    RENAMED.iter().find(|(former, _)| *former == path).map(|(_, now)| *now)
}
