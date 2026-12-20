# OpenBao as docs/operations/openbao.md describes it, on the private network only.
storage "raft" {
  path    = "/var/lib/openbao/data"
  node_id = "bao-1"
}
listener "tcp" {
  address         = "10.0.0.3:8200"
  cluster_address = "127.0.0.1:8201"
  tls_cert_file   = "/etc/openbao/tls/server.crt"
  tls_key_file    = "/etc/openbao/tls/server.key"
  tls_min_version = "tls13"
}
seal "static" {
  current_key_id = "unseal-1"
  current_key    = "file:///etc/openbao/unseal/unseal-1.key"
}
audit "file" "file" {
  options {
    file_path = "/var/log/openbao/audit.log"
  }
}
api_addr      = "https://10.0.0.3:8200"
cluster_addr  = "https://127.0.0.1:8201"
# The packaged unit grants no CAP_IPC_LOCK and turns swap off instead.
disable_mlock = true
