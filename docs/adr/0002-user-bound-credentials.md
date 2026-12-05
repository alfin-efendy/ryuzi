# Bind saved provider credentials to the Windows user

Ryuzi needs to remember provider credentials across restarts without storing portable plaintext secrets. The Windows adapter for `CredentialStore` uses current-user DPAPI; if protection fails, the save fails rather than falling back to plaintext. Credentials supplied through environment variables are not copied to persistent storage.
