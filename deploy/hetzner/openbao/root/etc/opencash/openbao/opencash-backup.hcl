path "sys/storage/raft/snapshot" {
  capabilities = ["read"]
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
# The key names, which hold no key material: the app server starts a backup when one is new
# (opencash-backup-new-key). A list path is a prefix (OpenBao docs, "Policies").
path "transit/keys/" {
  capabilities = ["list"]
}
# The restore test's synthetic canary: encrypt creates the key, decrypt reads it back from a
# restored snapshot (opencash-bao-restore-test). No vereniging key is in reach.
path "transit/encrypt/restore-canary" {
  capabilities = ["create", "update"]
}
path "transit/decrypt/restore-canary" {
  capabilities = ["update"]
}
