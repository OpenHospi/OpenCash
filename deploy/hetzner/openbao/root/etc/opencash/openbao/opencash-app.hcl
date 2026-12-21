# `read` answers a key's metadata, never the key itself (OpenBao Transit API, "Read key"): the hourly
# audit-anchors run checks that a departed vereniging's key is gone.
path "transit/keys/vereniging-*" {
  capabilities = ["read", "update"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
  }
}
path "transit/datakey/wrapped/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "bits" = []
  }
}
path "transit/decrypt/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "transit/rewrap/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "transit/keys/sign-in-lookup" {
  capabilities = ["update"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
  }
}
path "transit/hmac/sign-in-lookup" {
  capabilities = ["update"]
  allowed_parameters = {
    "input" = []
  }
}
# The applicant's contact for the review, sealed under one platform key (#1394); only the admin's
# token (opencash-admin.hcl) opens it.
path "transit/keys/signup-contacts" {
  capabilities = ["update"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
  }
}
path "transit/encrypt/signup-contacts" {
  capabilities = ["update"]
  allowed_parameters = {
    "plaintext" = []
  }
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
# The restore test's canary document: the app makes its key and one data key, and never unwraps it.
path "transit/keys/restore-canary-document" {
  capabilities = ["update"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
  }
}
path "transit/datakey/plaintext/restore-canary-document" {
  capabilities = ["update"]
  allowed_parameters = {
    "bits" = []
  }
}
# The anchors of the audit chains (src/audit_anchors.rs): the app adds an anchor and lists them,
# and no token of the app server may overwrite or delete one, so a removed tail of a chain shows.
# An anchor stays after its vereniging leaves; the deletion token has no right here either.
path "audit-anchors/*" {
  capabilities = ["create", "list"]
}
