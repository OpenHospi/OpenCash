# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# The policy of the one-off token that deletes a leaving vereniging's Transit
# key (docs/operations/openbao.md, "Deleting a key at exit"). Replace
# VERENIGING_ID with the vereniging's id before writing it; the app's token
# never holds these rights.
path "transit/keys/vereniging-VERENIGING_ID/config" {
  capabilities = ["update"]
  allowed_parameters = {
    "deletion_allowed" = ["true"]
  }
}
path "transit/keys/vereniging-VERENIGING_ID" {
  capabilities = ["delete"]
}
