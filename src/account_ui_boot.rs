//! Interactive development UI over the real account authority and GOP framebuffer.
#[cfg(not(feature = "usb-input-self-test"))]
use crate::keyboard::Keyboard;
use crate::{
    access::Mount,
    account_form::{Action, Form, Message, Page},
    account_screen,
    accounts::{self, Service, Session},
    ext4::write::Device,
    framebuffer::Framebuffer,
    memory::FrameAllocator,
    serial,
    ui_clock::Clock,
};
pub fn run<D: Device>(
    mount: &mut Mount<'_, '_, D>,
    frames: &mut FrameAllocator,
    display: &mut Framebuffer,
    now: u32,
    image: &[u8],
    timer: bool,
    #[cfg(feature = "usb-input-self-test")] input: Option<crate::usb::Controller>,
) -> Result<(), &'static [u8]> {
    #[cfg(not(feature = "desktop-session-self-test"))]
    let _ = (image, timer);
    let checkpoint = frames.checkpoint();
    let mut work = crate::password_memory::Workspace::allocate(frames)?;
    let result = (|| -> Result<(), &'static [u8]> {
        let mut entropy = crate::account_entropy::HardwareEntropy::new();
        let mut authority = Service::open(mount, &mut entropy)?;
        let mut form = Form::new(authority.needs_setup()?);
        let mut picker = crate::account_picker::Picker::new();
        picker.load(&authority)?;
        #[cfg(not(feature = "usb-input-self-test"))]
        let mut keyboard = Keyboard::new()?;
        #[cfg(feature = "usb-input-self-test")]
        let mut input = input.ok_or(&b"native USB input unavailable"[..])?;
        let clock = Clock::new()?;
        #[cfg(feature = "usb-input-self-test")]
        let mut pointer = {
            use crate::account_screen::Canvas;
            let (w, h) = display.size();
            crate::pointer::Pointer::new(w, h)
        };
        let mut session: Option<Session> = None;
        #[cfg(feature = "desktop-session-self-test")]
        let mut desktop = crate::desktop::Desktop::new();
        #[cfg(feature = "desktop-session-self-test")]
        let mut explorer: Option<crate::explorer::Explorer> = None;
        #[cfg(feature = "desktop-session-self-test")]
        let mut next_task = 1_u64;
        #[cfg(feature = "desktop-session-self-test")]
        let mut settings: Option<crate::account_settings::Settings> = None;
        #[cfg(feature = "registry-editor-preview")]
        let mut registry: Option<crate::registry_panel::Panel> = None;
        #[cfg(feature = "desktop-session-self-test")]
        let mut admin_panel: Option<crate::account_admin::Panel> = None;
        #[cfg(feature = "desktop-session-self-test")]
        let mut locked: Option<crate::account_lock::Lock> = None;
        #[cfg(not(feature = "account-ui-preview"))]
        let mut signed_in = false;
        #[cfg(not(feature = "account-ui-preview"))]
        let mut logged_out = false;
        account_screen::background(display);
        account_screen::render(display, &form.view(), true);
        if form.view().page == Page::Login {
            picker.render(display);
        }
        #[cfg(feature = "usb-input-self-test")]
        pointer.show(display);
        serial::write(if form.view().page == Page::Setup {
            b"sysVoid: account UI setup ready\r\n"
        } else {
            b"sysVoid: account UI login ready\r\n"
        });
        let mut clock_minute = u64::MAX;
        loop {
            let seconds = clock.seconds()?;
            crate::wall_clock::advance(seconds);
            if clock_minute != seconds {
                clock_minute = seconds;
                #[cfg(feature = "desktop-session-self-test")]
                if form.view().page == Page::Session && locked.is_none() {
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.hide(display);
                    crate::ui::taskbar(display, explorer.is_some());
                    if settings.is_some() || admin_panel.is_some() {
                        crate::ui::settings_indicator(display);
                    }
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                }
            }
            #[cfg(not(feature = "usb-input-self-test"))]
            let event = keyboard.poll();
            #[cfg(feature = "usb-input-self-test")]
            let event = match input.poll()? {
                Some(crate::usb::hid::Event::Key(key)) => {
                    pointer.hide(display);
                    Some(key)
                }
                Some(crate::usb::hid::Event::Pointer { dx, dy, buttons }) => {
                    pointer.hide(display);
                    let pressed = pointer.motion(dx, dy, buttons);
                    if pressed {
                        use crate::account_screen::Canvas;
                        let (x, y) = pointer.coordinates();
                        let (w, h) = display.size();
                        let shell_hit = if locked.is_none()
                            && session.is_some()
                            && form.view().page == Page::Session
                        {
                            crate::desktop::taskbar_hit(x, y, w, h)
                        } else {
                            None
                        };
                        let hit = if let Some(key) = shell_hit {
                            Some(key)
                        } else if let Some(panel) = locked.as_ref() {
                            use crate::account_screen::Canvas;
                            let (x, y) = pointer.coordinates();
                            let (w, h) = display.size();
                            panel.hit(x, y, w, h)
                        } else if let Some(panel) = admin_panel.as_ref() {
                            use crate::account_screen::Canvas;
                            let (x, y) = pointer.coordinates();
                            let (w, h) = display.size();
                            panel.hit(x, y, w, h)
                        } else if let Some(panel) = settings.as_ref() {
                            use crate::account_screen::Canvas;
                            let (x, y) = pointer.coordinates();
                            let (w, h) = display.size();
                            crate::account_settings::hit_for_user(
                                x,
                                y,
                                w,
                                h,
                                panel.view().administrator,
                            )
                        } else if let Some(browser) = explorer.as_ref() {
                            use crate::account_screen::Canvas;
                            let (x, y) = pointer.coordinates();
                            let (w, h) = display.size();
                            browser.hit(x, y, w, h)
                        } else if form.view().page == Page::Session {
                            use crate::account_screen::Canvas;
                            let (x, y) = pointer.coordinates();
                            let (w, h) = display.size();
                            desktop.hit(x, y, w, h)
                        } else {
                            let (x, y) = pointer.coordinates();
                            use crate::account_screen::Canvas;
                            let (w, h) = display.size();
                            if form.view().page == Page::Login {
                                picker
                                    .hit(x, y, w, h)
                                    .or_else(|| pointer.hit(form.view().page))
                            } else {
                                pointer.hit(form.view().page)
                            }
                        };
                        if hit.is_some() {
                            serial::write(b"sysVoid: USB pointer activated UI target\r\n");
                        }
                        pointer.show(display);
                        if hit.is_some() {
                            pointer.hide(display);
                        }
                        hit
                    } else {
                        pointer.show(display);
                        None
                    }
                }
                None => None,
            };
            let Some(mut key) = event else {
                core::hint::spin_loop();
                continue;
            };
            #[cfg(feature = "registry-editor-preview")]
            if registry.is_some() && (matches!(key, crate::account_form::Key::Lock | crate::account_form::Key::Applications | crate::account_form::Key::Focus(4001 | 4002 | 4004))) {
                if let Some(panel)=registry.take(){panel.close()?;}
                desktop.render(display,form.view().name);
            }
            #[cfg(feature = "desktop-session-self-test")]
            if locked.is_none()
                && session.is_some()
                && ((key == crate::account_form::Key::Applications
                    && (explorer.is_some() || settings.is_some() || admin_panel.is_some()))
                    || matches!(key, crate::account_form::Key::Focus(4001 | 4002 | 4004)))
            {
                // Dropping panels zeroizes unsent passwords and unfinished names.
                explorer = None;
                settings = None;
                admin_panel = None;
                if let crate::account_form::Key::Focus(i) = key {
                    key = crate::account_form::Key::Focus(i - 4000);
                    desktop.dismiss_menu();
                }
                desktop.render(display, form.view().name);
                serial::write(
                    b"sysVoid: taskbar switched application; unfinished forms cleared\r\n",
                );
            }
            #[cfg(feature = "desktop-session-self-test")]
            if let Some(panel) = locked.as_mut() {
                use crate::account_lock::{Action as LockAction, Message as LockMessage};
                match panel.input(key) {
                    LockAction::None => panel.render(display),
                    LockAction::SignOut => {
                        locked = None;
                        desktop = crate::desktop::Desktop::new();
                        form.logged_out();
                        #[cfg(not(feature = "account-ui-preview"))]
                        {
                            logged_out = true;
                        }
                        picker.load(&authority)?;
                        account_screen::background(display);
                        account_screen::render(display, &form.view(), true);
                        picker.render(display);
                        serial::write(b"sysVoid: account UI logged out from lock screen\r\n");
                    }
                    LockAction::Unlock => {
                        let (name, uid, password) = panel.credentials();
                        match authority.unlock(name, uid, password, work.blocks(), clock.seconds()?)
                        {
                            Ok(token) => {
                                authority.credentials(&token)?;
                                session = Some(token);
                                locked = None;
                                desktop.render(display, form.view().name);
                                serial::write(b"sysVoid: desktop unlocked with fresh session\r\n");
                            }
                            Err(error)
                                if error == accounts::INVALID_LOGIN
                                    || error == accounts::THROTTLED =>
                            {
                                panel.failed(if error == accounts::THROTTLED {
                                    LockMessage::Throttled
                                } else {
                                    LockMessage::Invalid
                                });
                                panel.render(display);
                                serial::write(b"sysVoid: desktop unlock refused\r\n");
                            }
                            Err(error) => return Err(error),
                        }
                    }
                }
                #[cfg(feature = "usb-input-self-test")]
                pointer.show(display);
                continue;
            }
            if form.view().page == Page::Login {
                if form.view().focus == 0
                    && matches!(
                        key,
                        crate::account_form::Key::Text(_)
                            | crate::account_form::Key::Backspace
                            | crate::account_form::Key::Clear
                    )
                {
                    picker.deselect();
                }
                let action = picker.input(key);
                if !matches!(action, crate::account_picker::Action::None) {
                    if let crate::account_picker::Action::Choose(name) = action {
                        if !form.select_name(&name.name[..name.length]) {
                            return Err(b"invalid sign-in label");
                        }
                        serial::write(b"sysVoid: local sign-in account selected\r\n");
                    }
                    picker.render(display);
                    account_screen::render(display, &form.view(), false);
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                    continue;
                }
            }
            #[cfg(feature = "desktop-session-self-test")]
            if form.view().page == Page::Session {
                if key == crate::account_form::Key::Lock {
                    // Secret dialogs and private previews are discarded before the lock screen.
                    explorer = None;
                    settings = None;
                    admin_panel = None;
                    desktop.dismiss_menu();
                }
                #[cfg(feature = "registry-editor-preview")]
                if let Some(panel)=registry.as_mut() {
                    let token=session.as_ref().ok_or(&b"registry session missing"[..])?;
                    if authority.profile(token)?.uid!=panel.owner(){return Err(b"registry session owner changed");}
                    use crate::registry_panel::Action as RegistryAction;
                    match panel.input(key) {
                        RegistryAction::Close => {
                            registry.take().unwrap().close()?;
                            desktop.render(display,form.view().name);
                        }
                        RegistryAction::Save => {
                            let mut bytes=[0;crate::win32_registry::MAX_SNAPSHOT];
                            let n=panel.snapshot(&mut bytes)?;
                            let saved=authority.save_registry(token,&bytes[..n],now).is_ok();
                            bytes.fill(0);
                            panel.saved(saved);
                            panel.render(display);
                        }
                        RegistryAction::Redraw=>panel.render(display),
                    }
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                    continue;
                }
                if let Some(panel) = admin_panel.as_mut() {
                    use crate::account_admin::Action as AdminAction;
                    let action = panel.input(key);
                    if action == AdminAction::Close {
                        admin_panel = None;
                        let administrator = authority
                            .profile(session.as_ref().ok_or(&b"settings session missing"[..])?)?
                            .administrator;
                        let panel = crate::account_settings::Settings::for_user(administrator);
                        crate::ui::wallpaper(display);
                        crate::account_settings::render(display, form.view().name, &panel.view());
                        settings = Some(panel);
                        serial::write(b"sysVoid: account administration closed\r\n");
                    } else if action == AdminAction::None {
                        panel.render(display);
                    } else {
                        let revoked = panel.perform(
                            &mut authority,
                            session.as_ref().ok_or(&b"admin session missing"[..])?,
                            action,
                            &mut entropy,
                            work.blocks(),
                            now,
                        )?;
                        if revoked {
                            admin_panel = None;
                            settings = None;
                            session = None;
                            explorer = None;
                            desktop = crate::desktop::Desktop::new();
                            form.account_changed();
                            #[cfg(not(feature = "account-ui-preview"))]
                            {
                                logged_out = true;
                            }
                            account_screen::background(display);
                            account_screen::render(display, &form.view(), true);
                            picker.load(&authority)?;
                            picker.render(display);
                            serial::write(
                                b"sysVoid: account administration signed out revoked session\r\n",
                            );
                        } else {
                            panel.render(display);
                            serial::write(b"sysVoid: account administration request handled\r\n");
                        }
                    }
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                    continue;
                }
                if let Some(panel) = settings.as_mut() {
                    use crate::account_settings::{
                        Action as SettingsAction, Message as SettingsMessage,
                    };
                    let previous = panel.view().message;
                    match panel.input(key) {
                        SettingsAction::Manage => {
                            let panel = crate::account_admin::Panel::new(
                                &authority,
                                session.as_ref().ok_or(&b"admin session missing"[..])?,
                            )?;
                            settings = None;
                            panel.render(display);
                            admin_panel = Some(panel);
                            serial::write(b"sysVoid: account administration ready\r\n");
                        }
                        SettingsAction::Close => {
                            settings = None;
                            desktop.render(display, form.view().name);
                            serial::write(b"sysVoid: account settings closed\r\n");
                        }
                        SettingsAction::Submit => {
                            let (old, new) = panel.passwords();
                            let changed = authority.change_password(
                                session.as_ref().ok_or(&b"settings session missing"[..])?,
                                old,
                                new,
                                &mut entropy,
                                work.blocks(),
                                clock.seconds()?,
                                now,
                            );
                            match changed {
                                Ok(()) => {
                                    // The committed password generation revokes this capability.
                                    // Do not log out an already-revoked token or retain old UI state.
                                    settings = None;
                                    session = None;
                                    explorer = None;
                                    desktop = crate::desktop::Desktop::new();
                                    form.password_changed();
                                    #[cfg(not(feature = "account-ui-preview"))]
                                    {
                                        logged_out = true;
                                    }
                                    account_screen::background(display);
                                    account_screen::render(display, &form.view(), true);
                                    picker.load(&authority)?;
                                    picker.render(display);
                                    serial::write(
                                        b"sysVoid: account password changed; sign in again\r\n",
                                    );
                                }
                                Err(error)
                                    if error == accounts::INVALID_LOGIN
                                        || error == accounts::THROTTLED =>
                                {
                                    panel.failed(if error == accounts::THROTTLED {
                                        SettingsMessage::Throttled
                                    } else {
                                        SettingsMessage::Invalid
                                    });
                                    crate::account_settings::render(
                                        display,
                                        form.view().name,
                                        &panel.view(),
                                    );
                                    serial::write(b"sysVoid: account password change refused\r\n");
                                }
                                Err(error) => return Err(error),
                            }
                        }
                        SettingsAction::None => {
                            if previous != panel.view().message
                                && matches!(
                                    panel.view().message,
                                    SettingsMessage::Policy | SettingsMessage::Mismatch
                                )
                            {
                                serial::write(b"sysVoid: account password confirmation or policy rejected\r\n");
                            }
                            crate::account_settings::render(
                                display,
                                form.view().name,
                                &panel.view(),
                            );
                        }
                    }
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                    continue;
                }
                if let Some(browser) = explorer.as_mut() {
                    let action = browser.input(key);
                    if action == crate::explorer::Action::Close {
                        explorer = None;
                        desktop.render(display, form.view().name);
                        serial::write(b"sysVoid: explorer closed\r\n");
                    } else {
                        if !matches!(
                            action,
                            crate::explorer::Action::None | crate::explorer::Action::Redraw
                        ) {
                            let mut io_start = None;
                            let mut transfer_started = 0;
                            let mut transfer_bytes = 0;
                            let mut checkpoint = 0;
                            let mut last_progress = None;
                            let mut last_paint = 0;
                            let mut advanced = false;
                            authority.with_access(
                                session.as_ref().ok_or(&b"explorer session missing"[..])?,
                                |access| browser.perform_with_progress(access, action, now, |progress| {
                                    let state = (progress.completed, progress.cancelling, progress.scanning);
                                    let stamp = clock.milliseconds()?;
                                    if io_start.is_none() { io_start=Some(crate::nvme::read_metrics()); transfer_started=stamp; }
                                    transfer_bytes=transfer_bytes.max(progress.total);
                                    if !progress.scanning && !progress.cancelling && progress.percent()/25 > checkpoint {
                                        checkpoint=progress.percent()/25;
                                        serial::write(b"sysVoid: transfer checkpoint bytes="); serial::write_hex(progress.completed);
                                        serial::write(b" elapsed_ms="); serial::write_hex(stamp-transfer_started); serial::write(b"\r\n");
                                    }
                                    if last_progress.is_none()
                                        || last_progress.is_some_and(|p: (u64,bool,bool)| p.1 != progress.cancelling || p.2 != progress.scanning)
                                        || !progress.scanning && !progress.cancelling && progress.percent() == 100
                                        || last_progress == Some((0, false, false)) && progress.completed > 0
                                        || stamp.saturating_sub(last_paint) >= 100 {
                                        last_paint = stamp;
                                        #[cfg(feature = "usb-input-self-test")]
                                        pointer.hide(display);
                                        crate::explorer::render_progress(display, progress, last_progress.is_none() || last_progress.is_some_and(|p| p.2 != progress.scanning));
                                        if last_progress.is_none() { serial::write(b"sysVoid: explorer copy started\r\n"); }
                                        last_progress = Some(state);
                                        #[cfg(feature = "usb-input-self-test")]
                                        pointer.show(display);
                                    }
                                    if !progress.scanning && progress.completed > 0 && !advanced {
                                        serial::write(b"sysVoid: explorer copy advanced\r\n"); advanced = true;
                                    }
                                    #[cfg(not(feature = "usb-input-self-test"))]
                                    if keyboard.poll() == Some(crate::account_form::Key::Escape) && !progress.cancelling { return Ok(false); }
                                    #[cfg(feature = "usb-input-self-test")]
                                    for _ in 0..32 {
                                        match input.poll()? {
                                            Some(crate::usb::hid::Event::Key(crate::account_form::Key::Escape)) => { if !progress.cancelling { return Ok(false); } },
                                            Some(crate::usb::hid::Event::Pointer { dx, dy, buttons }) => {
                                                pointer.hide(display);
                                                let pressed = pointer.motion(dx, dy, buttons);
                                                let (x, y) = pointer.coordinates();
                                                pointer.show(display);
                                                if !progress.cancelling && pressed && crate::explorer::CopyProgress::cancel_hit(x, y) { return Ok(false); }
                                            }
                                            Some(_) => {},
                                            None => break,
                                        }
                                    }
                                    Ok(true)
                                }),
                            )?;
                            if io_start.is_some() {
                                #[cfg(feature = "usb-input-self-test")]
                                pointer.hide(display);
                                crate::ui::wallpaper(display);
                            }
                            if let Some((reads, sectors)) = io_start {
                                let end = crate::nvme::read_metrics();
                                serial::write(b"sysVoid: transfer metrics bytes=");
                                serial::write_hex(transfer_bytes);
                                serial::write(b" elapsed_ms=");
                                serial::write_hex(
                                    clock.milliseconds()?.saturating_sub(transfer_started),
                                );
                                serial::write(b" reads=");
                                serial::write_hex(end.0 - reads);
                                serial::write(b" sectors=");
                                serial::write_hex(end.1 - sectors);
                                serial::write(b"\r\n");
                            }
                            serial::write(if browser.operation_cancelled() {
                                b"sysVoid: explorer copy cancelled\r\n"
                            } else if browser.operation_completed() {
                                b"sysVoid: explorer operation completed\r\n"
                            } else if browser.denied() {
                                b"sysVoid: explorer access refused\r\n"
                            } else if browser.dialog_open() {
                                b"sysVoid: explorer dialog ready\r\n"
                            } else if browser.in_bin() {
                                b"sysVoid: explorer recycle bin loaded\r\n"
                            } else if browser.mode == crate::explorer::Mode::Directory {
                                b"sysVoid: explorer directory loaded\r\n"
                            } else if browser.mode == crate::explorer::Mode::Preview {
                                b"sysVoid: explorer text preview ready\r\n"
                            } else {
                                b"sysVoid: explorer unsupported preview\r\n"
                            });
                        }
                        browser.render(display);
                    }
                    #[cfg(feature = "usb-input-self-test")]
                    pointer.show(display);
                    continue;
                }
                let menu_was_open = desktop.menu_open();
                match desktop.input(key) {
                    crate::desktop::Action::Lock => {
                        let token = session.take().ok_or(&b"lock session missing"[..])?;
                        let profile = authority.profile(&token)?;
                        authority.lock(&token)?;
                        explorer = None;
                        settings = None;
                        admin_panel = None;
                        desktop.dismiss_menu();
                        let panel = crate::account_lock::Lock::new(profile);
                        panel.render(display);
                        locked = Some(panel);
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        serial::write(b"sysVoid: desktop locked; capability revoked\r\n");
                        continue;
                    }
                    #[cfg(feature = "registry-editor-preview")]
                    crate::desktop::Action::Registry => {
                        let token=session.as_ref().ok_or(&b"registry session missing"[..])?;
                        let (uid,hive)=authority.open_registry(token)?;
                        let task=next_task;
                        next_task=next_task.checked_add(1).ok_or(&b"registry task IDs exhausted"[..])?;
                        let panel=crate::registry_panel::Panel::new(uid,task,hive)?;
                        crate::ui::wallpaper(display);
                        panel.render(display);
                        registry=Some(panel);
                        serial::write(b"sysVoid: Registry Editor opened for authenticated local user\r\n");
                        continue;
                    }
                    crate::desktop::Action::Settings => {
                        authority.credentials(
                            session.as_ref().ok_or(&b"settings session missing"[..])?,
                        )?;
                        let panel = crate::account_settings::Settings::for_user(
                            authority.profile(session.as_ref().unwrap())?.administrator,
                        );
                        crate::ui::wallpaper(display);
                        crate::account_settings::render(display, form.view().name, &panel.view());
                        settings = Some(panel);
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        serial::write(b"sysVoid: account settings ready\r\n");
                        continue;
                    }
                    crate::desktop::Action::Files | crate::desktop::Action::Bin => {
                        let mut browser = crate::explorer::Explorer::new(
                            authority.profile(session.as_ref().unwrap())?.uid,
                        )?;
                        authority.with_access(session.as_ref().unwrap(), |access| {
                            browser.prepare_folders(access, now)?;
                            browser.load(access)
                        })?;
                        if key == crate::account_form::Key::Focus(4) {
                            authority.with_access(session.as_ref().unwrap(), |access| {
                                browser.perform(access, crate::explorer::Action::Bin)
                            })?;
                        }
                        crate::ui::wallpaper(display);
                        browser.render(display);
                        explorer = Some(browser);
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        serial::write(b"sysVoid: explorer directory loaded\r\n");
                        continue;
                    }
                    crate::desktop::Action::Repaint => {
                        serial::write(if desktop.menu_open() {
                            b"sysVoid: application launcher open or updated\r\n"
                        } else if menu_was_open {
                            b"sysVoid: application launcher closed\r\n"
                        } else {
                            b"sysVoid: desktop selection updated\r\n"
                        });
                        desktop.render(display, form.view().name);
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        continue;
                    }
                    #[cfg(all(feature = "win32-desktop-self-test",not(feature = "usb-input-self-test")))]
                    crate::desktop::Action::WindowsApps => {
                        // Keyboard-only development shell, with one trusted
                        // catalog entry and session-bound installation authority.
                        let token=session.as_ref().ok_or(&b"Windows applications session missing"[..])?;
                        let admin=authority.profile(token)?.administrator;
                        let mut installed=authority.gui_status(token)?;
                        let mut message:&[u8]=b"";
                        let mut lock_requested=false;
                        serial::write(b"sysVoid: desktop Windows Applications manager opened\r\n");
                        loop{
                            crate::desktop_apps::render(display,installed,admin,message);
                            if message==b"Application closed" {serial::write(b"sysVoid: desktop GUI manager resumed after application exit\r\n");}
                            let k=loop{if let Some(k)=keyboard.poll(){break k;}core::hint::spin_loop();};
                            use crate::desktop_apps::Action as A;
                            match crate::desktop_apps::action(k,installed,admin){
                                A::Close=>break,
                                A::Lock=>{lock_requested=true;break;}
                                A::Install=>{
                                    if authority.gui_install(token,now).is_ok(){
                                        installed=authority.gui_status(token)?;
                                        message=b"Trusted package installed";
                                        serial::write(b"sysVoid: desktop GUI package installed by authenticated administrator\r\n");
                                    }else{message=b"Installation refused";}
                                }
                                A::Launch=>{
                                    let mut bytes=[0;crate::desktop_package::MAX];
                                    let n=authority.gui_load(token,&mut bytes)?;
                                    let id=next_task;
                                    next_task=next_task.checked_add(1).ok_or(&b"GUI task IDs exhausted"[..])?;
                                    authority.credentials(token)?;
                                    let result=crate::userspace::run_desktop_gui(frames,timer,display,&mut keyboard,form.view().name,&bytes[..n],id);
                                    bytes.fill(0);
                                    match result{
                                        Ok(lock)=>{message=b"Application closed";if lock{lock_requested=true;break;}}
                                        Err(_)=>{message=b"Application interrupted";}
                                    }
                                    desktop.render(display,form.view().name);
                                }
                                A::None=>{}
                            }
                        }
                        if lock_requested{
                            let token=session.take().ok_or(&b"GUI lock session missing"[..])?;
                            let profile=authority.profile(&token)?;
                            authority.lock(&token)?;
                            desktop.dismiss_menu();
                            let panel=crate::account_lock::Lock::new(profile);
                            panel.render(display);locked=Some(panel);
                            serial::write(b"sysVoid: desktop locked; capability revoked\r\n");
                        }else{desktop.render(display,form.view().name);}
                        continue;
                    }
                    #[cfg(all(feature = "win32-desktop-self-test",feature = "usb-input-self-test"))]
                    crate::desktop::Action::WindowsApps => {continue;}
                    crate::desktop::Action::Launch => {
                        desktop.render(display, form.view().name);
                        let interrupted = crate::desktop::launch(
                            &mut authority,
                            session.as_ref().ok_or(&b"desktop session missing"[..])?,
                            frames,
                            image,
                            timer,
                            now,
                            &mut next_task,
                        )?;
                        desktop.state = if interrupted {
                            crate::desktop::State::Interrupted
                        } else {
                            crate::desktop::State::Complete
                        };
                        desktop.render(display, form.view().name);
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        serial::write(if interrupted {
                            b"sysVoid: desktop application fault contained; session retained and task resources released\r\n"
                        } else {
                            b"sysVoid: desktop application completed and task resources released\r\n"
                        });
                        continue;
                    }
                    crate::desktop::Action::None => {
                        #[cfg(feature = "usb-input-self-test")]
                        pointer.show(display);
                        continue;
                    }
                    crate::desktop::Action::Logout => {
                        key = crate::account_form::Key::Escape;
                    }
                }
            }
            let old = form.view().page;
            let old_message = form.view().message;
            match form.input(key) {
                Action::Submit => {
                    let (name, password) = form.credentials();
                    if old == Page::Setup {
                        match authority.setup(name, password, &mut entropy, work.blocks(), now) {
                            Ok(_) => {
                                form.created();
                                serial::write(b"sysVoid: account UI account created\r\n");
                            }
                            Err(_) => {
                                form.failed(Message::Unavailable);
                                serial::write(b"sysVoid: account UI setup refused\r\n");
                            }
                        }
                    } else {
                        match authority.login(name, password, work.blocks(), clock.seconds()?) {
                            Ok(token) => {
                                // Derive the credential while the capability is live;
                                // no root credentials are exposed to the frontend.
                                authority.credentials(&token)?;
                                session = Some(token);
                                #[cfg(not(feature = "account-ui-preview"))]
                                {
                                    signed_in = true;
                                }
                                form.authenticated();
                                #[cfg(feature = "desktop-session-self-test")]
                                {
                                    desktop = crate::desktop::Desktop::new();
                                }
                                serial::write(b"sysVoid: account UI authenticated uid=");
                                serial::write_hex(u64::from(
                                    authority.profile(session.as_ref().unwrap())?.uid,
                                ));
                                serial::write(b"\r\n");
                            }
                            Err(error) => {
                                form.failed(if error == accounts::THROTTLED {
                                    Message::Throttled
                                } else if error == accounts::INVALID_LOGIN {
                                    Message::InvalidLogin
                                } else {
                                    Message::Unavailable
                                });
                                serial::write(b"sysVoid: account UI login refused\r\n");
                            }
                        }
                    }
                }
                Action::Logout => {
                    authority.logout(session.take().ok_or(&b"account UI session missing"[..])?)?;
                    #[cfg(feature = "desktop-session-self-test")]
                    {
                        explorer = None;
                        settings = None;
                        admin_panel = None;
                    }
                    form.logged_out();
                    #[cfg(not(feature = "account-ui-preview"))]
                    {
                        logged_out = true;
                    }
                    serial::write(b"sysVoid: account UI logged out\r\n");
                }
                Action::FinishTest => {
                    #[cfg(not(feature = "account-ui-preview"))]
                    if signed_in
                        && logged_out
                        && form.view().page == Page::Login
                        && session.is_none()
                    {
                        serial::write(b"sysVoid: graphical account workflow completed\r\n");
                        return Ok(());
                    }
                }
                Action::None => {}
            }
            if old_message != form.view().message && form.view().message == Message::Mismatch {
                serial::write(b"sysVoid: account UI confirmation rejected\r\n");
            }
            #[cfg(feature = "desktop-session-self-test")]
            if form.view().page == Page::Session {
                desktop.render(display, form.view().name);
                #[cfg(feature = "usb-input-self-test")]
                pointer.show(display);
                continue;
            }
            if old != form.view().page {
                account_screen::background(display);
                if form.view().page == Page::Login {
                    picker.load(&authority)?;
                }
            }
            account_screen::render(display, &form.view(), old != form.view().page);
            if form.view().page == Page::Login {
                picker.render(display);
            }
            #[cfg(feature = "usb-input-self-test")]
            pointer.show(display);
        }
    })();
    drop(work);
    // On success all task contexts, handles and temporary frames have ended.
    // After an uncertain task/I/O failure retain allocated frames until halt.
    if result.is_ok() {
        unsafe {
            frames.rewind(checkpoint);
        }
    }
    if result.is_err() {
        let mut unavailable = Form::new(false);
        unavailable.failed(Message::Unavailable);
        account_screen::background(display);
        account_screen::render(display, &unavailable.view(), true);
        serial::write(b"sysVoid: account UI unavailable\r\n");
    }
    result
}
