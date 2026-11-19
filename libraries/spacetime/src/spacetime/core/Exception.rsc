module spacetime::core::Exception

data STException = ModelMigrationFail() | TypeCheckFail(str) | NoSafePoint();