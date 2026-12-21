path "transit/keys/vereniging-*" {
  capabilities = ["update"]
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
# The applicant's contact for the review, sealed under one platform key (#1394).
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
path "transit/decrypt/signup-contacts" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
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
