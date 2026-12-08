//! Fallback XFixes + lecture/écriture CLIPBOARD + focus / XTest.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self as std_mpsc, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use shared_types::{RunaError, WindowToken};
use shared_utils::should_emit_impulse;
use tokio::sync::mpsc;
use tracing::{debug, warn};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, CLIENT_MESSAGE_EVENT, ClientMessageEvent, ConnectionExt as _, CreateWindowAux,
    EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, PropMode, SELECTION_NOTIFY_EVENT,
    SelectionNotifyEvent, SelectionRequestEvent, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::clipboard::ClipboardImpulse;

const COALESCE_MS: u64 = 85;
const SUPPRESS_WRITE_MS: u64 = 350;
const PROP_NAME: &str = "RUNA_CLIPBOARD";
const IGNORED_CLIPBOARD_MANAGERS: &[&str] = &[
    "klipper",
    "copyq",
    "gpaste",
    "parcellite",
    "clipit",
    "diodon",
    "xfce4-clipman",
    "qlipper",
    "greenclip",
];

pub enum ClipCmd {
    Read(Sender<Result<String, RunaError>>),
    Write {
        text: String,
        reply: Sender<Result<(), RunaError>>,
    },
    Stop,
}

struct Atoms {
    clipboard: Atom,
    utf8: Atom,
    targets: Atom,
    property: Atom,
    incr: Atom,
    net_wm_pid: Atom,
}

fn intern(conn: &RustConnection, name: &str) -> Result<Atom, RunaError> {
    Ok(conn
        .intern_atom(false, name.as_bytes())
        .map_err(x_err)?
        .reply()
        .map_err(x_err)?
        .atom)
}

fn x_err(e: impl std::fmt::Display) -> RunaError {
    RunaError::Clipboard {
        message: format!("X11: {e}"),
    }
}

fn focus_err(e: impl std::fmt::Display) -> RunaError {
    RunaError::WindowFocus {
        message: format!("X11: {e}"),
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn spawn_watcher(
    impulse_tx: mpsc::Sender<ClipboardImpulse>,
    suppress_until_ms: Arc<AtomicU64>,
    emit_impulses: bool,
) -> Result<(Sender<ClipCmd>, std::thread::JoinHandle<()>), RunaError> {
    let (cmd_tx, cmd_rx) = std_mpsc::channel::<ClipCmd>();
    let (ready_tx, ready_rx) = std_mpsc::channel::<Result<(), RunaError>>();

    let join = std::thread::Builder::new()
        .name("lin-clipboard".into())
        .spawn(move || {
            if let Err(err) =
                thread_main(emit_impulses, impulse_tx, suppress_until_ms, cmd_rx, &ready_tx)
            {
                let _ = ready_tx.send(Err(err));
            }
        })
        .map_err(|e| RunaError::Clipboard {
            message: format!("spawn x11 clipboard: {e}"),
        })?;

    ready_rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|_| RunaError::Clipboard {
            message: "timeout démarrage x11 clipboard".into(),
        })??;

    Ok((cmd_tx, join))
}

fn thread_main(
    emit_impulses: bool,
    impulse_tx: mpsc::Sender<ClipboardImpulse>,
    suppress_until_ms: Arc<AtomicU64>,
    cmd_rx: Receiver<ClipCmd>,
    ready_tx: &Sender<Result<(), RunaError>>,
) -> Result<(), RunaError> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(x_err)?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let win = conn.generate_id().map_err(x_err)?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        x11rb::protocol::xproto::WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )
    .map_err(x_err)?;
    conn.flush().map_err(x_err)?;

    let atoms = Atoms {
        clipboard: intern(&conn, "CLIPBOARD")?,
        utf8: intern(&conn, "UTF8_STRING")?,
        targets: intern(&conn, "TARGETS")?,
        property: intern(&conn, PROP_NAME)?,
        incr: intern(&conn, "INCR")?,
        net_wm_pid: intern(&conn, "_NET_WM_PID")?,
    };

    if emit_impulses {
        xfixes::query_version(&conn, 5, 0)
            .map_err(x_err)?
            .reply()
            .map_err(x_err)?;
        conn.xfixes_select_selection_input(
            win,
            atoms.clipboard,
            xfixes::SelectionEventMask::SET_SELECTION_OWNER,
        )
        .map_err(x_err)?;
        conn.flush().map_err(x_err)?;
    }

    let _ = ready_tx.send(Ok(()));

    let mut has_emitted = false;
    let mut last_at = Instant::now();
    let mut owned_text: Option<Vec<u8>> = None;
    let self_pid = std::process::id();

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ClipCmd::Stop => return Ok(()),
                ClipCmd::Read(reply) => {
                    let result =
                        read_clipboard(&conn, win, &atoms, owned_text.as_deref());
                    let _ = reply.send(result);
                }
                ClipCmd::Write { text, reply } => {
                    let until = now_epoch_ms().saturating_add(SUPPRESS_WRITE_MS);
                    suppress_until_ms.store(until, Ordering::SeqCst);
                    owned_text = Some(text.into_bytes());
                    let result = conn
                        .set_selection_owner(win, atoms.clipboard, x11rb::CURRENT_TIME)
                        .map_err(x_err)
                        .and_then(|_| conn.flush().map_err(x_err));
                    let _ = reply.send(result.map(|_| ()));
                }
            }
        }

        match conn.poll_for_event().map_err(x_err)? {
            Some(Event::XfixesSelectionNotify(ev)) if emit_impulses => {
                if ev.subtype != xfixes::SelectionEvent::SET_SELECTION_OWNER
                    || ev.owner == 0
                    || ev.owner == win
                {
                    continue;
                }
                if is_ignored_owner(&conn, ev.owner, atoms.net_wm_pid, self_pid) {
                    debug!(owner = ev.owner, "XFixes selection ignorée (Runa ou clipboard manager)");
                    continue;
                }
                let epoch = now_epoch_ms();
                if epoch < suppress_until_ms.load(Ordering::SeqCst) {
                    debug!("XFixes selection supprimée (écriture interne)");
                } else {
                    let now = Instant::now();
                    if should_emit_impulse(has_emitted, last_at, now, COALESCE_MS) {
                        has_emitted = true;
                        last_at = now;
                        let impulse = ClipboardImpulse::clipboard(None);
                        if let Err(err) = impulse_tx.try_send(impulse) {
                            debug!(?err, "impulsion XFixes non envoyée");
                        } else {
                            debug!("XFixes → impulsion");
                        }
                    } else {
                        debug!("XFixes selection coalescée");
                    }
                }
            }
            Some(Event::SelectionRequest(ev)) => {
                if let Some(ref data) = owned_text {
                    handle_selection_request(&conn, &atoms, &ev, data)?;
                }
            }
            Some(Event::SelectionClear(_)) => {
                owned_text = None;
            }
            Some(_) => {}
            None => {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn is_ignored_owner(
    conn: &RustConnection,
    owner: Window,
    net_wm_pid: Atom,
    self_pid: u32,
) -> bool {
    if let Ok(Some(pid)) = window_pid(conn, owner, net_wm_pid)
        && pid == self_pid
    {
        return true;
    }
    if let Ok(cookie) = conn.get_property(false, owner, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
        && let Ok(reply) = cookie.reply()
    {
        let class_str = String::from_utf8_lossy(&reply.value).to_ascii_lowercase();
        if IGNORED_CLIPBOARD_MANAGERS
            .iter()
            .any(|mgr| class_str.contains(mgr))
        {
            return true;
        }
    }
    false
}

fn handle_selection_request(
    conn: &RustConnection,
    atoms: &Atoms,
    ev: &SelectionRequestEvent,
    data: &[u8],
) -> Result<(), RunaError> {
    let property = if ev.target == atoms.targets {
        let values: [u32; 2] = [atoms.utf8, atoms.targets];
        conn.change_property32(
            PropMode::REPLACE,
            ev.requestor,
            ev.property,
            AtomEnum::ATOM,
            &values,
        )
        .map_err(x_err)?;
        ev.property
    } else if ev.target == atoms.utf8 || ev.target == Atom::from(AtomEnum::STRING) {
        conn.change_property8(
            PropMode::REPLACE,
            ev.requestor,
            ev.property,
            atoms.utf8,
            data,
        )
        .map_err(x_err)?;
        ev.property
    } else {
        Atom::from(AtomEnum::NONE)
    };

    let event = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: ev.time,
        requestor: ev.requestor,
        selection: ev.selection,
        target: ev.target,
        property,
    };
    conn.send_event(false, ev.requestor, EventMask::NO_EVENT, event)
        .map_err(x_err)?;
    conn.flush().map_err(x_err)?;
    Ok(())
}

fn read_clipboard(
    conn: &RustConnection,
    win: Window,
    atoms: &Atoms,
    owned_text: Option<&[u8]>,
) -> Result<String, RunaError> {
    conn.delete_property(win, atoms.property).map_err(x_err)?;
    conn.convert_selection(
        win,
        atoms.clipboard,
        atoms.utf8,
        atoms.property,
        x11rb::CURRENT_TIME,
    )
    .map_err(x_err)?;
    conn.flush().map_err(x_err)?;

    let deadline = Instant::now() + Duration::from_millis(500);
    loop {
        if Instant::now() > deadline {
            return Err(RunaError::Clipboard {
                message: "timeout ConvertSelection".into(),
            });
        }
        match conn.poll_for_event().map_err(x_err)? {
            Some(Event::SelectionNotify(ev)) if ev.property != Atom::from(AtomEnum::NONE) => {
                break;
            }
            Some(Event::SelectionNotify(_)) => {
                return Ok(String::new());
            }
            Some(Event::SelectionRequest(ev)) => {
                if let Some(data) = owned_text {
                    handle_selection_request(conn, atoms, &ev, data)?;
                }
            }
            Some(_) | None => std::thread::sleep(Duration::from_millis(5)),
        }
    }

    let prop = conn
        .get_property(false, win, atoms.property, AtomEnum::ANY, 0, u32::MAX)
        .map_err(x_err)?
        .reply()
        .map_err(x_err)?;

    if prop.type_ == atoms.incr {
        return Err(RunaError::Clipboard {
            message: "transfert INCR non supporté (texte trop long)".into(),
        });
    }

    String::from_utf8(prop.value).map_err(|e| RunaError::Clipboard {
        message: format!("utf-8 X11: {e}"),
    })
}

pub fn stop_watcher(cmd_tx: Sender<ClipCmd>, join: std::thread::JoinHandle<()>) {
    let _ = cmd_tx.send(ClipCmd::Stop);
    if let Err(err) = join.join() {
        warn!(?err, "join x11 clipboard échoué");
    }
}

pub fn cmd_read(cmd_tx: &Sender<ClipCmd>) -> Result<String, RunaError> {
    let (tx, rx) = std_mpsc::channel();
    cmd_tx
        .send(ClipCmd::Read(tx))
        .map_err(|_| RunaError::Clipboard {
            message: "thread x11 arrêté".into(),
        })?;
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| RunaError::Clipboard {
            message: "timeout lecture X11".into(),
        })?
}

pub fn cmd_write(cmd_tx: &Sender<ClipCmd>, text: String) -> Result<(), RunaError> {
    let (tx, rx) = std_mpsc::channel();
    cmd_tx
        .send(ClipCmd::Write { text, reply: tx })
        .map_err(|_| RunaError::Clipboard {
            message: "thread x11 arrêté".into(),
        })?;
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| RunaError::Clipboard {
            message: "timeout écriture X11".into(),
        })?
}

/// Capture la fenêtre active via `_NET_ACTIVE_WINDOW` → PID + Window ID.
pub fn capture_foreground_window() -> Result<WindowToken, RunaError> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(focus_err)?;
    let root = conn.setup().roots[screen_num].root;
    let net_active = intern(&conn, "_NET_ACTIVE_WINDOW").map_err(focus_err)?;
    let net_pid = intern(&conn, "_NET_WM_PID").map_err(focus_err)?;

    let Some(active) = active_window_id(&conn, root, net_active)? else {
        return Ok(WindowToken::Unknown);
    };

    let pid = window_pid(&conn, active, net_pid)?.unwrap_or(0);
    if pid != 0 && pid == std::process::id() {
        return Ok(WindowToken::Unknown);
    }
    Ok(WindowToken::Linux {
        pid,
        window_id: Some(active),
    })
}

fn active_window_id(
    conn: &RustConnection,
    root: Window,
    net_active: Atom,
) -> Result<Option<Window>, RunaError> {
    let reply = conn
        .get_property(false, root, net_active, AtomEnum::WINDOW, 0, 1)
        .map_err(focus_err)?
        .reply()
        .map_err(focus_err)?;
    Ok(reply.value32().and_then(|mut i| i.next()).filter(|&w| w != 0))
}

fn window_exists_in_client_list(
    conn: &RustConnection,
    root: Window,
    target: Window,
) -> Result<bool, RunaError> {
    for atom_name in ["_NET_CLIENT_LIST", "_NET_CLIENT_LIST_STACKING"] {
        let atom = intern(conn, atom_name).map_err(focus_err)?;
        let Ok(cookie) = conn.get_property(false, root, atom, AtomEnum::WINDOW, 0, 1024) else {
            continue;
        };
        let Ok(reply) = cookie.reply() else {
            continue;
        };
        if let Some(mut windows) = reply.value32()
            && windows.any(|w| w == target)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn resolve_target_window(
    conn: &RustConnection,
    root: Window,
    net_pid: Atom,
    token: &WindowToken,
) -> Result<Option<Window>, RunaError> {
    let WindowToken::Linux { pid, window_id } = token else {
        return Ok(None);
    };
    if let Some(wid) = window_id
        && *wid != 0
        && window_exists_in_client_list(conn, root, *wid)?
    {
        return Ok(Some(*wid));
    }
    if *pid != 0 {
        return find_window_by_pid(conn, root, net_pid, *pid);
    }
    Ok(None)
}

pub fn is_window_valid(token: &WindowToken) -> bool {
    let WindowToken::Linux { pid, window_id } = token else {
        return false;
    };
    if window_id.is_none() && *pid == 0 {
        return false;
    }
    let Ok((conn, screen_num)) = RustConnection::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;
    let Ok(net_pid) = intern(&conn, "_NET_WM_PID") else {
        return false;
    };
    resolve_target_window(&conn, root, net_pid, token)
        .ok()
        .flatten()
        .is_some()
}

pub fn is_window_foreground(token: &WindowToken) -> bool {
    let WindowToken::Linux { pid, window_id } = token else {
        return false;
    };
    let Ok((conn, screen_num)) = RustConnection::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;
    let Ok(net_active) = intern(&conn, "_NET_ACTIVE_WINDOW") else {
        return false;
    };
    let Ok(Some(active)) = active_window_id(&conn, root, net_active) else {
        return false;
    };
    if let Some(wid) = window_id
        && *wid != 0
    {
        return active == *wid;
    }
    if *pid != 0
        && let Ok(net_pid) = intern(&conn, "_NET_WM_PID")
        && let Ok(Some(active_pid)) = window_pid(&conn, active, net_pid)
    {
        return active_pid == *pid;
    }
    false
}

/// Restaure le focus via message client `_NET_ACTIVE_WINDOW` avec confirmation active.
pub fn restore_focus(token: &WindowToken) -> Result<(), RunaError> {
    let WindowToken::Linux { pid, window_id } = token else {
        return Ok(());
    };
    if *pid == 0 && window_id.is_none() {
        return Ok(());
    }
    let (conn, screen_num) = RustConnection::connect(None).map_err(focus_err)?;
    let root = conn.setup().roots[screen_num].root;
    let net_pid = intern(&conn, "_NET_WM_PID").map_err(focus_err)?;
    let net_active = intern(&conn, "_NET_ACTIVE_WINDOW").map_err(focus_err)?;

    let win = resolve_target_window(&conn, root, net_pid, token)?.ok_or_else(|| {
        RunaError::WindowFocus {
            message: format!("fenêtre cible introuvable (pid={pid})"),
        }
    })?;

    if active_window_id(&conn, root, net_active)? == Some(win) {
        return Ok(());
    }

    // Source indication = 2 (pager/application).
    let data = [2u32, x11rb::CURRENT_TIME, 0, 0, 0];
    let event = ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window: win,
        type_: net_active,
        data: data.into(),
    };
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )
    .map_err(focus_err)?;
    conn.flush().map_err(focus_err)?;

    for _ in 0..14 {
        if active_window_id(&conn, root, net_active)? == Some(win) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    Err(RunaError::WindowFocus {
        message: "focus X11 cible non confirmé".into(),
    })
}

fn find_window_by_pid(
    conn: &RustConnection,
    root: Window,
    net_pid: Atom,
    pid: u32,
) -> Result<Option<Window>, RunaError> {
    for atom_name in ["_NET_CLIENT_LIST", "_NET_CLIENT_LIST_STACKING"] {
        let atom = intern(conn, atom_name).map_err(focus_err)?;
        let Ok(cookie) = conn.get_property(false, root, atom, AtomEnum::WINDOW, 0, 1024) else {
            continue;
        };
        let Ok(reply) = cookie.reply() else {
            continue;
        };
        let Some(windows) = reply.value32() else {
            continue;
        };
        for win in windows {
            if window_pid(conn, win, net_pid)? == Some(pid) {
                return Ok(Some(win));
            }
        }
    }
    Ok(None)
}

fn window_pid(conn: &RustConnection, win: Window, net_pid: Atom) -> Result<Option<u32>, RunaError> {
    let cookie = conn
        .get_property(false, win, net_pid, AtomEnum::CARDINAL, 0, 1)
        .map_err(focus_err)?;
    let reply = cookie.reply().map_err(focus_err)?;
    Ok(reply.value32().and_then(|mut i| i.next()))
}

fn is_keycode_pressed(keys: &[u8; 32], keycode: u8) -> bool {
    let byte = usize::from(keycode / 8);
    let bit = keycode % 8;
    keys.get(byte).is_some_and(|b| (b & (1 << bit)) != 0)
}

fn wait_x11_keys_released(conn: &RustConnection, keycodes: &[u8]) {
    let deadline = Instant::now() + Duration::from_millis(180);
    while Instant::now() < deadline {
        let Ok(cookie) = conn.query_keymap() else {
            return;
        };
        let Ok(reply) = cookie.reply() else {
            return;
        };
        if keycodes
            .iter()
            .all(|&kc| !is_keycode_pressed(&reply.keys, kc))
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn active_window_is_terminal(conn: &RustConnection, root: Window) -> bool {
    let Ok(net_active) = intern(conn, "_NET_ACTIVE_WINDOW") else {
        return false;
    };
    let Ok(Some(active)) = active_window_id(conn, root, net_active) else {
        return false;
    };
    let Ok(cookie) = conn.get_property(false, active, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
    else {
        return false;
    };
    let Ok(reply) = cookie.reply() else {
        return false;
    };
    let class_str = String::from_utf8_lossy(&reply.value);
    crate::linux_select::is_linux_terminal_wm_class(&class_str)
}

fn resolve_x11_paste_keycodes(conn: &RustConnection) -> (u8, u8, u8, u8) {
    let setup = conn.setup();
    let min_kc = setup.min_keycode;
    let max_kc = setup.max_keycode;
    let count = max_kc.saturating_sub(min_kc).saturating_add(1);
    if let Ok(cookie) = conn.get_keyboard_mapping(min_kc, count)
        && let Ok(reply) = cookie.reply()
    {
        let ctrl = crate::linux_select::find_keycode_for_keysyms(
            min_kc,
            reply.keysyms_per_keycode,
            &reply.keysyms,
            &[0xffe3],
        )
        .unwrap_or(37);
        let shift = crate::linux_select::find_keycode_for_keysyms(
            min_kc,
            reply.keysyms_per_keycode,
            &reply.keysyms,
            &[0xffe1],
        )
        .unwrap_or(50);
        let v_kc = crate::linux_select::find_keycode_for_keysyms(
            min_kc,
            reply.keysyms_per_keycode,
            &reply.keysyms,
            &[0x0076, 0x0056],
        )
        .unwrap_or(55);
        let ret_kc = crate::linux_select::find_keycode_for_keysyms(
            min_kc,
            reply.keysyms_per_keycode,
            &reply.keysyms,
            &[0xff0d],
        )
        .unwrap_or(36);
        return (ctrl, shift, v_kc, ret_kc);
    }
    (37, 50, 55, 36)
}

fn send_xtest_key(conn: &RustConnection, event_type: u8, keycode: u8) -> Result<(), RunaError> {
    conn.xtest_fake_input(event_type, keycode, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0)
        .map_err(|e| RunaError::InjectionFallback {
            message: format!("XTest: {e}"),
        })?;
    conn.flush().map_err(|e| RunaError::InjectionFallback {
        message: format!("XTest flush: {e}"),
    })?;
    Ok(())
}

/// Simule Ctrl+V (ou Ctrl+Shift+V dans un terminal) via XTest avec keycodes résolus dynamiquement.
pub fn paste_ctrl_v() -> Result<(), RunaError> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|e| RunaError::InjectionFallback {
        message: format!("X11 connect: {e}"),
    })?;
    let root = conn.setup().roots[screen_num].root;

    let (ctrl_kc, shift_kc, v_kc, ret_kc) = resolve_x11_paste_keycodes(&conn);
    wait_x11_keys_released(&conn, &[ret_kc, ctrl_kc, shift_kc]);

    let is_terminal = active_window_is_terminal(&conn, root);

    send_xtest_key(&conn, KEY_PRESS_EVENT, ctrl_kc)?;
    std::thread::sleep(Duration::from_millis(12));

    if is_terminal {
        send_xtest_key(&conn, KEY_PRESS_EVENT, shift_kc)?;
        std::thread::sleep(Duration::from_millis(12));
    }

    send_xtest_key(&conn, KEY_PRESS_EVENT, v_kc)?;
    std::thread::sleep(Duration::from_millis(12));

    send_xtest_key(&conn, KEY_RELEASE_EVENT, v_kc)?;
    std::thread::sleep(Duration::from_millis(12));

    if is_terminal {
        send_xtest_key(&conn, KEY_RELEASE_EVENT, shift_kc)?;
        std::thread::sleep(Duration::from_millis(12));
    }

    send_xtest_key(&conn, KEY_RELEASE_EVENT, ctrl_kc)?;
    Ok(())
}
