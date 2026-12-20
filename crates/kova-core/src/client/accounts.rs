use std::sync::Arc;

use crate::{AccountCommand, AuthAnswer, MediaRef, login::LoginMethod};

use super::{Client, command::Command};

impl Client {
    pub fn login(&self, homeserver: String, user: String, password: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::Password { user, password },
        });
    }

    pub fn login_oauth(&self, homeserver: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::OAuth { register: false },
        });
    }

    pub fn register(&self, homeserver: String, user: String, password: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::Register { user, password },
        });
    }

    pub fn register_oauth(&self, homeserver: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::OAuth { register: true },
        });
    }

    pub fn login_again(&self, password: String) {
        self.command(Command::LoginAgain(LoginMethod::Password {
            user: String::new(),
            password,
        }));
    }

    pub fn login_again_sso(&self, provider: String) {
        self.command(Command::LoginAgain(LoginMethod::Sso {
            provider,
            register: false,
        }));
    }

    pub fn login_again_oauth(&self) {
        self.command(Command::LoginAgain(LoginMethod::OAuth { register: false }));
    }

    pub fn login_with_qr_code(&self, homeserver: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::Qr { code: None },
        });
    }

    pub fn login_by_scanning(&self, code: Vec<u8>) {
        self.command(Command::Login {
            homeserver: String::new(),
            method: LoginMethod::Qr { code: Some(code) },
        });
    }

    pub fn qr_login(&self, command: crate::QrLoginCommand) {
        self.command(Command::QrLogin(command));
    }

    pub fn cancel_login(&self) {
        self.command(Command::CancelLogin);
    }

    pub fn reset_password(
        &self,
        homeserver: String,
        email: String,
        new_password: String,
        log_out_devices: bool,
    ) {
        self.command(Command::ResetPassword {
            homeserver,
            email,
            new_password,
            log_out_devices,
        });
    }

    pub fn answer_auth(&self, id: u64, answer: AuthAnswer) {
        self.command(Command::AnswerAuth { id, answer });
    }

    pub fn load_login_icon(&self, homeserver: String, icon: MediaRef) {
        self.command(Command::LoadLoginIcon { homeserver, icon });
    }

    pub fn login_sso(&self, homeserver: String, provider: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::Sso {
                provider,
                register: false,
            },
        });
    }

    pub fn register_sso(&self, homeserver: String, provider: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::Sso {
                provider,
                register: true,
            },
        });
    }

    pub fn login_with_code(&self, homeserver: String) {
        self.command(Command::Login {
            homeserver,
            method: LoginMethod::DeviceCode,
        });
    }

    pub fn discover_login(&self, homeserver: String) {
        self.command(Command::Discover(homeserver));
    }

    pub fn unlock_storage(&self, password: String) {
        self.command(Command::UnlockStorage(password));
    }

    pub fn forget_locked_storage(&self) {
        self.command(Command::ForgetLockedStorage);
    }

    pub fn protect_storage(&self, password: Option<String>) {
        self.command(Command::ProtectStorage(password));
    }

    pub fn load_storage_protection(&self) {
        self.command(Command::LoadStorageProtection);
    }

    pub fn switch_account(&self, id: Arc<str>) {
        self.command(Command::SwitchAccount(id));
    }

    pub fn logout(&self) {
        self.command(Command::Logout { everywhere: false });
    }

    pub fn logout_everywhere(&self) {
        self.command(Command::Logout { everywhere: true });
    }

    pub fn account(&self, command: AccountCommand) {
        self.command(Command::Account(command));
    }

    pub fn recover(&self, key: String) {
        self.command(Command::Recover(key));
    }

    pub fn enable_recovery(&self) {
        self.command(Command::EnableRecovery);
    }

    pub fn security(&self, command: crate::SecurityCommand) {
        self.command(Command::Security(command));
    }

    pub fn admin(&self, command: crate::AdminCommand) {
        self.command(Command::Admin(command));
    }

    pub fn identity(&self, command: crate::IdentityCommand) {
        self.command(Command::Identity(command));
    }
}
