path "transit/keys/vereniging-*" {
  capabilities = ["update", "delete"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
    "deletion_allowed" = ["true"]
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
path "auth/token/renew-self" {
  capabilities = ["update"]
}
