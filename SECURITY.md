# Security Policy

Do not commit router credentials, voucher inventories containing active codes, production SQLite databases, unencrypted backups, private keys, or real customer information.

Report vulnerabilities privately to the repository owner. Do not publish exploit details before a fix is available.

Router connections must validate TLS certificates and use least-privilege RouterOS accounts. Plaintext API fallback is prohibited. Logs and diagnostics must redact secrets and voucher credentials.
