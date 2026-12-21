# The token of every admin request (src/encryption.rs, as_admin): it opens the applicant's sealed
# contact for the review and nothing else, so an admin handler reaches no vereniging's key.
path "transit/decrypt/signup-contacts" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
