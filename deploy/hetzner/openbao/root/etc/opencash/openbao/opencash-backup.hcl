path "sys/storage/raft/snapshot" {
  capabilities = ["read"]
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
# The restore test's synthetic canary: encrypt creates the key, decrypt reads it back from a
# restored snapshot (opencash-bao-restore-test). No vereniging key is in reach.
path "transit/encrypt/restore-canary" {
  capabilities = ["create", "update"]
}
path "transit/decrypt/restore-canary" {
  capabilities = ["update"]
}
