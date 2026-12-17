// The theme kept with the account: a signed-in user's is the same in
// every browser and in the launcher (its "Colours: as on the site"). The
// account's taken as the page opens; the user's changes sent to it (a
// colour being dragged: once it rests).
import {api, me} from './dom.mjs'

me({page: false}).then(user => {
    if (!user) return
    if (user.theme) Theme.load(user.theme)
    let timer
    Theme.onChange(() => {
        clearTimeout(timer)
        timer = setTimeout(() => api('me/theme', {page: false, method: 'PUT', headers: {'content-type': 'application/json'}, body: JSON.stringify(Theme.saved)}).catch(() => {}), 600)
    })
})
