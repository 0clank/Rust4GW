//! How the user logs in to a game that is started from here: what is told to the game for that.

use std::path::Path;
use std::{fs, io};

use gw_core::Login;

/// The number of the game in Steam. With it in this file next to the program, a game that was not started by Steam still
/// belongs to it. Not in the original. GW Launcher does the same.
const STEAM_FILE: &str = "steam_appid.txt";
const STEAM_NUMBER: &str = "29720";

/// What comes behind the program in the command line.
#[cfg(windows)]
pub(super) fn arguments(login: Login) -> &'static str {
    match login {
        // Players set it in Steam to log in with an ArenaNet account
        Login::Portal => " -provider Portal",
        Login::Normal | Login::Steam => "",
    }
}

/// Writes the file for Steam into the folder of the game, or takes away one from an earlier start. A file with anything else in
/// it is left alone.
pub(super) fn prepare(folder: &Path, login: Login) -> io::Result<()> {
    let file = folder.join(STEAM_FILE);
    let there = match fs::read(&file) {
        Ok(there) => Some(there),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let is_ours = there.as_deref().map(<[u8]>::trim_ascii) == Some(STEAM_NUMBER.as_bytes());
    match (login, is_ours) {
        (Login::Steam, false) => fs::write(file, STEAM_NUMBER),
        (Login::Normal | Login::Portal, true) => fs::remove_file(file),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_for_steam_is_there_only_for_a_login_with_steam() {
        let folder = std::env::temp_dir().join(format!("rust4gw-login-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("steam_appid.txt");
        prepare(&folder, Login::Normal).unwrap();
        assert!(!file.exists());
        prepare(&folder, Login::Steam).unwrap();
        // The page of the game in the shop is store.steampowered.com/app/29720
        assert_eq!(fs::read_to_string(&file).unwrap(), "29720");
        prepare(&folder, Login::Portal).unwrap();
        assert!(!file.exists());

        // Of somebody else
        fs::write(&file, "480").unwrap();
        prepare(&folder, Login::Normal).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "480");
        fs::remove_dir_all(folder).unwrap();
    }
}
