record! {
    out Deletion {
        by: Option<String>,
        reason: Option<String>,
    }
}

choice! {
    out MessageWarning {
        NotEncrypted,
        UnverifiedPerson,
        IdentityChanged,
        UnverifiedDevice,
        UnknownDevice,
        UncertainOrigin,
        WrongSender,
    }
}

record! {
    both MapPlace {
        latitude: f64,
        longitude: f64,
    }
}

choice! {
    out UndecryptableReason {
        WaitingForKey,
        SentBeforeYouJoined,
        BackupIsOff,
        IdentityChanged,
        UnverifiedDevice,
        UnknownDevice,
        OwnDeviceUnverified,
    }
}
