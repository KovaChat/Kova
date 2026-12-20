use crate::{cross::IntoCore, types::*};

use super::Client;

#[uniffi::export]
impl Client {
    pub fn login(&self, homeserver: String, user: String, password: String) {
        self.0.login(
            homeserver.into_core(),
            user.into_core(),
            password.into_core(),
        );
    }

    pub fn login_oauth(&self, homeserver: String) {
        self.0.login_oauth(homeserver.into_core());
    }

    pub fn register(&self, homeserver: String, user: String, password: String) {
        self.0.register(
            homeserver.into_core(),
            user.into_core(),
            password.into_core(),
        );
    }

    pub fn register_oauth(&self, homeserver: String) {
        self.0.register_oauth(homeserver.into_core());
    }

    pub fn login_again(&self, password: String) {
        self.0.login_again(password.into_core());
    }

    pub fn login_again_sso(&self, provider: String) {
        self.0.login_again_sso(provider.into_core());
    }

    pub fn login_again_oauth(&self) {
        self.0.login_again_oauth();
    }

    pub fn login_with_qr_code(&self, homeserver: String) {
        self.0.login_with_qr_code(homeserver);
    }

    pub fn login_by_scanning(&self, code: Vec<u8>) {
        self.0.login_by_scanning(code);
    }

    pub fn qr_login(&self, command: QrLoginCommand) {
        self.0.qr_login(command.into_core());
    }

    pub fn cancel_login(&self) {
        self.0.cancel_login();
    }

    pub fn reset_password(
        &self,
        homeserver: String,
        email: String,
        new_password: String,
        log_out_devices: bool,
    ) {
        self.0.reset_password(
            homeserver.into_core(),
            email.into_core(),
            new_password.into_core(),
            log_out_devices.into_core(),
        );
    }

    pub fn answer_auth(&self, id: u64, answer: AuthAnswer) {
        self.0.answer_auth(id.into_core(), answer.into_core());
    }

    pub fn load_login_icon(&self, homeserver: String, icon: MediaRef) {
        self.0
            .load_login_icon(homeserver.into_core(), icon.into_core());
    }

    pub fn login_sso(&self, homeserver: String, provider: String) {
        self.0
            .login_sso(homeserver.into_core(), provider.into_core());
    }

    pub fn register_sso(&self, homeserver: String, provider: String) {
        self.0
            .register_sso(homeserver.into_core(), provider.into_core());
    }

    pub fn login_with_code(&self, homeserver: String) {
        self.0.login_with_code(homeserver.into_core());
    }

    pub fn discover_login(&self, homeserver: String) {
        self.0.discover_login(homeserver.into_core());
    }

    pub fn unlock_storage(&self, password: String) {
        self.0.unlock_storage(password.into_core());
    }

    pub fn forget_locked_storage(&self) {
        self.0.forget_locked_storage();
    }

    pub fn protect_storage(&self, password: Option<String>) {
        self.0.protect_storage(password.into_core());
    }

    pub fn load_storage_protection(&self) {
        self.0.load_storage_protection();
    }

    pub fn switch_account(&self, id: String) {
        self.0.switch_account(id.into_core());
    }

    pub fn logout(&self) {
        self.0.logout();
    }

    pub fn logout_everywhere(&self) {
        self.0.logout_everywhere();
    }

    pub fn account(&self, command: AccountCommand) {
        self.0.account(command.into_core());
    }

    pub fn recover(&self, key: String) {
        self.0.recover(key.into_core());
    }

    pub fn enable_recovery(&self) {
        self.0.enable_recovery();
    }

    pub fn security(&self, command: SecurityCommand) {
        self.0.security(command.into_core());
    }

    pub fn admin(&self, command: AdminCommand) {
        self.0.admin(command.into_core());
    }

    pub fn identity(&self, command: IdentityCommand) {
        self.0.identity(command.into_core());
    }
}
