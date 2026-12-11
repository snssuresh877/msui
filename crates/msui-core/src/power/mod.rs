pub mod focus;
pub mod policy;

pub use focus::{FocusModeManager, FocusModeState};
pub use policy::{PolicyAction, PowerPolicyEngine};

use std::process::Command;

pub struct SystemControl;

impl SystemControl {
    fn spawn_reaped(mut cmd: Command) {
        if let Ok(mut child) = cmd.spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }

    pub fn lock() {
        Self::spawn_reaped(Command::new("hyprlock"));
    }

    pub fn suspend() {
        let mut cmd = Command::new("systemctl");
        cmd.arg("suspend");
        Self::spawn_reaped(cmd);
    }

    pub fn reboot() {
        let mut cmd = Command::new("systemctl");
        cmd.arg("reboot");
        Self::spawn_reaped(cmd);
    }

    pub fn poweroff() {
        let mut cmd = Command::new("systemctl");
        cmd.arg("poweroff");
        Self::spawn_reaped(cmd);
    }

    pub fn logout() {
        let mut cmd = Command::new("hyprctl");
        cmd.args(["dispatch", "exit"]);
        Self::spawn_reaped(cmd);
    }

    pub fn screenshot() {
        let script = r##"
sleep 0.15
DIR="$HOME/Pictures/Screenshots"
mkdir -p "$DIR"
FILE="$DIR/Screenshot_$(date +%Y%m%d_%H%M%S).png"

if command -v slurp >/dev/null 2>&1; then
    GEOM=$(slurp -d -b "#00000044" -c "#00d4ffaa" -w 2 2>/dev/null)
    STATUS=$?
    if [ $STATUS -eq 0 ] && [ -n "$GEOM" ]; then
        grim -g "$GEOM" "$FILE"
    else
        exit 0
    fi
else
    grim "$FILE"
fi

if [ -f "$FILE" ]; then
    command -v wl-copy >/dev/null 2>&1 && wl-copy < "$FILE"
    command -v notify-send >/dev/null 2>&1 && notify-send -a msUI -i "$FILE" "Screenshot Saved" "Copied to clipboard and saved to ~/Pictures/Screenshots"
fi
"##;
        let _ = Command::new("sh")
            .arg("-c")
            .arg(script)
            .spawn();
    }

    pub fn launch_terminal(preferred: &str) {
        let preferred = preferred.trim();
        if !preferred.is_empty()
            && Self::spawn_terminal_cmd(preferred) {
                return;
            }

        const FALLBACK_TERMINALS: &[&str] = &[
            "kitty",
            "foot",
            "alacritty",
            "ghostty",
            "wezterm",
            "xterm",
            "gnome-terminal",
            "konsole",
            "xfce4-terminal",
            "terminator",
        ];

        for term in FALLBACK_TERMINALS {
            if *term != preferred && Self::spawn_terminal_cmd(term) {
                tracing::info!("Launched fallback terminal: {}", term);
                return;
            }
        }

        let _ = Command::new("notify-send")
            .args([
                "-a",
                "msUI",
                "-i",
                "utilities-terminal",
                "Terminal Launch Error",
                &format!("Could not launch terminal '{}' or any fallback (kitty, foot, etc.)", preferred),
            ])
            .spawn();
    }

    pub fn launch_btop(preferred: &str) {
        let preferred = preferred.trim();
        if !preferred.is_empty()
            && Self::spawn_btop_cmd(preferred) {
                return;
            }

        const FALLBACK_TERMINALS: &[&str] = &[
            "foot",
            "kitty",
            "ghostty",
            "alacritty",
            "wezterm",
            "xterm",
            "gnome-terminal",
            "konsole",
            "xfce4-terminal",
        ];

        for term in FALLBACK_TERMINALS {
            if *term != preferred && Self::spawn_btop_cmd(term) {
                tracing::info!("Launched btop in fallback terminal: {}", term);
                return;
            }
        }

        let _ = Command::new("notify-send")
            .args([
                "-a",
                "msUI",
                "-i",
                "utilities-system-monitor",
                "System Monitor Launch Error",
                "Could not launch btop. Please ensure btop and a terminal (foot/kitty) are installed.",
            ])
            .spawn();
    }

    fn spawn_btop_cmd(term: &str) -> bool {
        let mut cmd = Command::new(term);
        match term {
            "foot" => {
                cmd.args(["--app-id=btop_float", "-T", "System Activity", "-e", "btop"]);
            }
            "kitty" => {
                cmd.args(["--class", "btop_float", "-T", "System Activity", "btop"]);
            }
            "ghostty" => {
                cmd.args(["--class=btop_float", "--title=System Activity", "-e", "btop"]);
            }
            "alacritty" => {
                cmd.args(["--class", "btop_float,btop_float", "-t", "System Activity", "-e", "btop"]);
            }
            "wezterm" => {
                cmd.args(["start", "--class", "btop_float", "btop"]);
            }
            _ => {
                cmd.args(["-e", "btop"]);
            }
        }
        match cmd.spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                true
            }
            Err(_) => false,
        }
    }

    fn spawn_terminal_cmd(cmd_name: &str) -> bool {
        match Command::new(cmd_name).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                true
            }
            Err(_) => false,
        }
    }
}
