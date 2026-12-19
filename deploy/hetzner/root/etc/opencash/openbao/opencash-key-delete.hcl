# The token of the exit deletion, which only opencash-key-deletion.service reads,
# as its own system user: it allows a vereniging's Transit key to be deleted
# (POST .../config with deletion_allowed, then DELETE) and nothing else. The glob
# is a prefix match, so it covers the key's config path too (OpenBao docs,
# "Policies"). The app's own token cannot delete a key.
path "transit/keys/vereniging-*" {
  capabilities = ["update", "delete"]
  allowed_parameters = {
    "deletion_allowed" = ["true"]
  }
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
