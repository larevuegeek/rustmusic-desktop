use super::*;

const MOUNT: &str = "/tmp/.mount_rustmuboDjlg";

fn cleaned(value: &str) -> Option<Option<String>> {
    without_mount(&value.replace("@", MOUNT), MOUNT)
}

#[test]
fn a_variable_set_only_by_the_appimage_is_removed() {
    assert_eq!(cleaned("@/usr/lib/:@/usr/lib/x86_64-linux-gnu/:@/lib64/:"), Some(None));
    assert_eq!(cleaned("@/usr/"), Some(None));
    assert_eq!(cleaned("@"), Some(None));
}

#[test]
fn the_paths_of_the_system_are_kept_in_order() {
    assert_eq!(cleaned("@/usr/bin/:@/bin/:/usr/local/bin:/usr/bin"), Some(Some("/usr/local/bin:/usr/bin".into())));
    assert_eq!(cleaned("@/usr/share/:/usr/share/ubuntu:/usr/share"), Some(Some("/usr/share/ubuntu:/usr/share".into())));
}

#[test]
fn the_other_variables_are_left_alone() {
    assert_eq!(cleaned("/usr/lib:"), None);
    assert_eq!(cleaned("unix:path=/run/user/1000/bus"), None);
    assert_eq!(cleaned("@Other/lib"), None);
    assert_eq!(cleaned("/home/me/RustMusic.AppImage"), None);
    assert_eq!(without_mount("/usr/lib", ""), None);
    assert_eq!(without_mount("/usr/lib", "/"), None);
}
