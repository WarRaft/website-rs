// The live connection (/api/ws, a WebSocket; signed in by the cookie, or
// no one's: then read only): notifications as they're made, the unread
// count, the chat's rooms. Opened again when it's lost (a moment later,
// then longer); each opening told (`{type: 'open'}`: what was asked of
// the last one, a room joined, asked again).
const listeners = new Set()
let ws = null
let wait = 1000

function open() {
    ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/ws`)
    ws.addEventListener('open', () => {
        wait = 1000
        for (const f of listeners) f({type: 'open'})
    })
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
 * `f` told of each message (`{type: 'open'}`, `{type: 'unread', unread}`,
 * `{type: 'notification', item, unread}`, `{type: 'chat', room, lines}`
 * …); the connection opened with the first.
 * @returns {() => void} to stop
 */
export function listen(f) {
    listeners.add(f)
    if (!ws) open()
    else if (ws.readyState === WebSocket.OPEN) f({type: 'open'})
    return () => listeners.delete(f)
}

/** A message sent, if the connection's open (else its `open` asks again). */
export function send(msg) {
    if (ws?.readyState === WebSocket.OPEN) ws.send(JSON.stringify(msg))
}

