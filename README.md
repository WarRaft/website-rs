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

Its layout is its other sites': `/var/www/html/warraft/bin/warraft-linux`
(run by the systemd service `WarRaft`), `public/` beside `bin/`, nginx in
front (TLS) giving `public/` itself and the rest to 127.0.0.1:3000 (the
server's settings: the private nazarpunk/server).

Nothing about it is in this repository (it's public): no address, user,
password or key. `deploy.sh` reaches it by an alias of your own
`~/.ssh/config`, by key only (it never asks for a password):

```
Host warraft
    HostName <the server's address>
    User <its user>
    IdentityFile ~/.ssh/<its key>
```

The key's public half goes once in the user's `~/.ssh/authorized_keys`
on the server (`ssh-copy-id warraft`), and `ssh warraft` once to know
the server's key. A user other than root restarts the service by
`sudo -n` (sudoers: `<user> ALL=(root) NOPASSWD: /usr/bin/systemctl
restart WarRaft`).
