// The live connection (/api/ws, a WebSocket, signed in): notifications
// as they're made, the unread count. Opened again when it's lost (a
// moment later, then longer), not when signed out.
const listeners = new Set()
let ws = null
let wait = 1000

function open() {
    ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/ws`)
    ws.addEventListener('open', () => { wait = 1000 })
    ws.addEventListener('message', e => {
        let msg
        try {
            msg = JSON.parse(e.data)
        } catch (_) {
            return
        }
        for (const f of listeners) f(msg)
    })
    ws.addEventListener('close', () => {
        setTimeout(open, wait)
        wait = Math.min(wait * 2, 60000)
    })
}

/**
 * `f` told of each message (`{type: 'unread', unread}`, `{type:
 * 'notification', item, unread}`); the connection opened with the first.
 * @returns {() => void} to stop
 */
export function listen(f) {
    listeners.add(f)
    if (!ws) open()
    return () => listeners.delete(f)
}
