//! The shipped samples whose file has another name since an earlier release:
//! a track, a song or a kit saved then still finds them.

use crate::kit::Kit;

/// The former path of each and the one it has now.
const RENAMED: [(&str, &str); 2] = [("8bits/cow.wav", "8bits/cow-c5.wav"), ("electro/cow.wav", "electro/cow-c5.wav")];

/// The path the sample once at `path` has now; `None` when it was not renamed.
#[must_use]
pub fn renamed_path(path: &str) -> Option<&'static str> {
    RENAMED.iter().find(|(former, _)| *former == path).map(|(_, now)| *now)
}

/// Give the samples of the user's `edited` kits the path their file has now,
/// removed ones included. A former path that still `exists` is a file of the
/// user's: it stays, and the shipped one is not added beside it.
pub fn update_paths(edited: &mut [Kit], exists: impl Fn(&str) -> bool) {
    for kit in edited {
        let mut replaced = Vec::new();
        for sample in &mut kit.samples {
            let Some(now) = renamed_path(&sample.path) else { continue };
            if exists(&sample.path) {
                replaced.push(now.to_owned());
            } else {
                now.clone_into(&mut sample.path);
            }
        }
        for path in &mut kit.removed {
            if let Some(now) = renamed_path(path) {
                now.clone_into(path);
            }
        }
        kit.removed.extend(replaced);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::KitSample;

    #[test]
    fn a_kit_saved_with_a_former_path_takes_the_new_one_but_for_a_file_of_the_users() {
        let sample = |path: &str| KitSample { path: path.into(), gain_db: -3.0, ..KitSample::default() };
        let kit = |samples, removed| Kit { name: "k".into(), samples, removed, ..Kit::default() };
        let mut kits = [
            kit(vec![sample("8bits/cow.wav"), sample("8bits/kick.wav")], Vec::new()),
            kit(vec![sample("electro/cow.wav")], Vec::new()),
            kit(Vec::new(), vec!["8bits/cow.wav".into()]),
        ];
        update_paths(&mut kits, |path| path == "electro/cow.wav");
        assert_eq!(kits[0].samples, [sample("8bits/cow-c5.wav"), sample("8bits/kick.wav")]);
        assert_eq!(kits[1].samples, [sample("electro/cow.wav")]);
        assert_eq!(kits[1].removed, ["electro/cow-c5.wav"]);
        assert_eq!(kits[2].removed, ["8bits/cow-c5.wav"]);
    }
}
