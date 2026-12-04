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
) -> Result<(), &'static [u8]> {
    let result = crate::account_boot::with_workspace(frames, |workspace| {
        let mut entropy = crate::account_entropy::HardwareEntropy::new();
        let mut authority = Service::open(mount, &mut entropy)?;
        let mut form = Form::new(authority.needs_setup()?);
        let mut keyboard = Keyboard::new()?;
        let clock = Clock::new()?;
        let mut session: Option<Session> = None;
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
            let old = form.view().page;
            let old_message = form.view().message;
            match form.input(key) {
                Action::Submit => {
                    let (name, password) = form.credentials();
                    if old == Page::Setup {
                        match authority.setup(name, password, &mut entropy, workspace, now) {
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
                        match authority.login(name, password, workspace, clock.seconds()?) {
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
            account_screen::render(display, &form.view(), old != form.view().page);
        }
    });
    if result.is_err() {
        let mut unavailable = Form::new(false);
        unavailable.failed(Message::Unavailable);
        account_screen::background(display);
        account_screen::render(display, &unavailable.view(), true);
        serial::write(b"sysVoid: account UI unavailable\r\n");
    }
    result
}
