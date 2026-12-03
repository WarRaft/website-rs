# WarRaft

The site of the WarRaft community: https://warraft.org/. One Rust server
(`src/`) gives the pages and the files of `public/` itself, the same on
this machine as on the server.

## Working on it

- `./run.sh`: built and run here, at http://127.0.0.1:3000 (stop with
  Ctrl+C, run again after a change).
- `./build.sh`: the Linux binary (what the server runs).
- `./deploy.sh`: what's committed built, sent to the server and switched
  to (the service restarted; the last five releases kept).

## The server

Nothing about it is in this repository (it's public): no address, user,
password or key. `deploy.sh` reaches it by an alias of your own
`~/.ssh/config`:

```
Host warraft
    HostName <the server's address>
    User warraft
    IdentityFile ~/.ssh/warraft
```

Once, on the server (as root):

1. A user of its own, logged in by key only:
   `useradd -m -s /bin/bash warraft`, your public key in
   `/home/warraft/.ssh/authorized_keys`.
2. Its folder: `mkdir -p /srv/warraft/releases && chown -R warraft: /srv/warraft`.
3. Its right to restart the site and nothing else
   (`visudo -f /etc/sudoers.d/warraft`):
   `warraft ALL=(root) NOPASSWD: /usr/bin/systemctl restart warraft`.
4. The service: [server/warraft.service](server/warraft.service) in
   `/etc/systemd/system/`, `systemctl enable warraft`.
5. nginx in front for TLS: [server/nginx.conf](server/nginx.conf).
6. ssh by keys only (`/etc/ssh/sshd_config`: `PasswordAuthentication no`,
   `PermitRootLogin prohibit-password`), and the server's key known here
   (`ssh warraft` once, its fingerprint checked).
