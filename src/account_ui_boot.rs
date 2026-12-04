//! Interactive development UI over the real account authority and GOP framebuffer.
use crate::{
    access::Mount,
    account_form::{Action, Form, Message, Page},
    account_screen,
    accounts::{self, Service, Session},
    ext4::write::Device,
    framebuffer::Framebuffer,
    keyboard::Keyboard,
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
) -> Result<(), &'static [u8]> {
    #[cfg(not(feature = "desktop-session-self-test"))]
    let _ = (image, timer);
    let checkpoint = frames.checkpoint();
    let mut work = crate::password_memory::Workspace::allocate(frames)?;
    let result = (|| -> Result<(), &'static [u8]> {
        let mut entropy = crate::account_entropy::HardwareEntropy::new();
        let mut authority = Service::open(mount, &mut entropy)?;
        let mut form = Form::new(authority.needs_setup()?);
        let mut keyboard = Keyboard::new()?;
        let clock = Clock::new()?;
        let mut session: Option<Session> = None;
        #[cfg(feature = "desktop-session-self-test")]
        let mut desktop = crate::desktop::Desktop::new();
        #[cfg(feature = "desktop-session-self-test")]
        let mut next_task = 1_u64;
        #[cfg(not(feature = "account-ui-preview"))]
        let mut signed_in = false;
        #[cfg(not(feature = "account-ui-preview"))]
        let mut logged_out = false;
        account_screen::background(display);
        account_screen::render(display, &form.view(), true);
        serial::write(if form.view().page == Page::Setup {
            b"sysVoid: account UI setup ready\r\n"
        } else {
            b"sysVoid: account UI login ready\r\n"
        });
        loop {
            let Some(key) = keyboard.poll() else {
                core::hint::spin_loop();
                continue;
            };
            #[cfg(feature = "desktop-session-self-test")]
            if form.view().page == Page::Session {
                match desktop.input(key) {
                    crate::desktop::Action::Launch => {
                        crate::desktop::render(display, form.view().name, desktop.state);
                        crate::desktop::launch(
                            &mut authority,
                            session.as_ref().ok_or(&b"desktop session missing"[..])?,
                            frames,
                            image,
                            timer,
                            now,
                            &mut next_task,
                        )?;
                        desktop.state = crate::desktop::State::Complete;
                        crate::desktop::render(display, form.view().name, desktop.state);
                        serial::write(b"sysVoid: desktop application completed and task resources released\r\n");
                        continue;
                    }
                    crate::desktop::Action::None => continue,
                    crate::desktop::Action::Logout => {}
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
                crate::desktop::render(display, form.view().name, desktop.state);
                continue;
            }
            account_screen::render(display, &form.view(), old != form.view().page);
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
