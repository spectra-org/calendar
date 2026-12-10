# Calendar app protocol (v1)

Unix socket, one JSON object per line, like Spectra's daemon ([docs/protocol.md](https://github.com/spectra-org/shell/blob/master/docs/protocol.md)).

## Calendar service (090; calendar 067, 069, 070)

The calendar is its own app (this repo): the service `spectra-calendar serve` syncs, caches, writes and applies privacy, and answers on its own socket, `$XDG_RUNTIME_DIR/spectra-calendar.sock`, or `<SPECTRA_SOCKET>-calendar` when `SPECTRA_SOCKET` is set (mode 0600; one service per socket: a `flock` on `<socket>.lock`; a socket that answers means one runs). The calendar messages of this document moved there unchanged: client → service `calendar`, `calendar_sync`, `calendar_show`, `calendar_create`, `calendar_update`, `calendar_delete`, `calendar_undo`, `calendar_parse`; service → client `calendar` (and its pushes), `calendar_write`, `calendar_parsed`, `error` (`calendar: …`). Where their text says "the daemon", read "the service". The daemon's socket no longer takes them (an unknown type there).

Client → service, besides those:
```json
{"type":"hello","client":"shell"}
{"type":"host","sharing":true}
{"type":"quit"}
```
`hello` is optional (`client` names it in the log). `host` comes from a host (the Spectra daemon, on connect and on every change): a screen is shared (sharing mode or the share hold), so `[calendar.modes] sharing` applies to `state.calendar.private`, every `calendar` reply and push, and writes (`private`); the service keeps the last value until a host says otherwise (also when the host goes). `quit` stops the service: held deletes are sent first (up to 5 s), then every client gets `bye`.

Service → client:
```json
{"type":"hello","version":1,"pid":4242,"build":"1234-1795269891.742173828"}
{"type":"state","calendar":{…state.calendar…}}
{"type":"bye"}
```
`hello` first on every connection; `state` right after and on every change: `calendar` as `state.calendar` above, with `widget.monitors` and `widget.follow_targets` empty (monitor roles are Spectra's). `bye`: stopped on purpose (`quit`); clients don't start it again on their own until a service answers again (its `hello`). Only clients connected at the quit get `bye`; one connecting while the service stops is closed at once without `hello` (it starts a new one when none answers). Without `quit` the service ends on SIGTERM/SIGINT (held deletes first) or 10 s after its last client left with nothing held. A valid config change (calendar.toml or `[calendar]`, watched every 500 ms) sends held deletes, then restarts the calendar loop; the host's privacy stays.

The daemon's `state.calendar` is the service's with `monitors` and `follow_targets` resolved; while no service answers it is built from the config (no accounts, `from`/`to` empty). The daemon starts the service (`spectra-calendar serve`: `SPECTRA_CALENDAR`, else beside the daemon's binary, else PATH; output to `calendar/service.log` in the state dir) while `[calendar]` is on with an account, backing off from 1 s to 30 s; not again after a `bye` until a service answers again, nor when the binary is missing (logged once). The shell starts it too when none answered for ~4 s while the daemon says the calendar is on (not after a `bye`). `spectra-calendar restart` stops it and starts a new one ([shell: tools/dev](https://github.com/spectra-org/shell/blob/master/tools/dev) --watch after a rebuild).

Search (103, the calendar window; additive):
```json
{"type":"calendar_search","req":"s1","text":"lunch anna","limit":200}
{"type":"calendar_found","req":"s1","text":"lunch anna","hidden":false,"more":false,"events":[{…as in calendar…}]}
```
`calendar_search` (client → service) searches the events the service publishes (shown calendars only, held deletes left out, the whole known range `state.calendar` `from`/`to`): every whitespace-separated term of `text` must appear, in any case, in the event's `title`, `location` or `notes`. `limit` is optional (default 200, at most 500; 0 counts as 1). The reply `calendar_found` goes to the asker only, at once: `req` and `text` as asked, `events` sorted by start (then `id`), `more` true when cut at the limit. Blank `text`: no events. While `private` is not `none` (sharing, `busy` or `hidden`) it finds nothing: `hidden` true, `events` empty (no text while a screen is shared). The daemon never sends it (it never sees event text).

Accounts (106, the accounts kit; additive, client → service, each answered `calendar_done` to the asker only):
```json
{"type":"account_add","req":"r1","form":{"kind":"nextcloud","name":"cloud","url":"https://cloud.example.net"}}
{"type":"account_add","req":"r2","form":{"kind":"caldav","name":"work","url":"https://dav.example.net/cal/","username":"me","password":"…"}}
{"type":"account_add","req":"r2b","form":{"kind":"nextcloud","name":"alice","shared":"nextcloud"}}
{"type":"account_add","req":"r2c","form":{"kind":"nextcloud","name":"cloud","url":"https://cloud.example.net","share":true}}
{"type":"account_test","req":"r3","form":{…as account_add…}}
{"type":"account_test","req":"r4","account":"cloud"}
{"type":"account_login","req":"r5","account":"cloud","form":{"password":"…"}}
{"type":"account_answer","req":"r6","address":"…"}
{"type":"account_cancel","req":"r7"}
{"type":"account_logout","req":"r8","account":"cloud"}
{"type":"account_remove","req":"r9","account":"work"}
{"type":"calendar_done","req":"r1","ok":true,"error":null}
```
Accounts live in the app (`<state>/calendar/accounts.json`, the kit's store: fields, never secrets); `[[calendar.accounts]]` in the config are managed by it (merged first, their fields locked). The config's accounts are copied into the file once where the calendar ran before (a `synced.json` or cache in the state dir; logged, the config is never written). Accounts added in the app turn the calendar on unless the config sets `enable` itself. Passwords go to the keyring under the account's name (as since 067), or come from `password_file`/`password_command`. `account_add`: `kind` `nextcloud` (Nextcloud Login Flow v2: `state.calendar.signin` shows step `browser` with `url`, the login page the app opens; the service polls every 3 s, 20 min at most; with a `password` typed in, an app password is checked as CalDAV instead) or `caldav` (`url`, `username`, `password`, checked by finding the calendar home); once signed in the account is added and the calendar restarts with it. Shared accounts (shell 174 NA2, `<state>/spectra/accounts.json`): `form.shared` (a shared Nextcloud account's name) adds an account using it with no sign-in (`signin` shows `done` at once); `form.share` true makes a Nextcloud sign-in the shared account (its app password at `spectra/<name>` in the keyring). Accounts in `state.calendar.accounts` carry `shared` (the name; empty: their own login) and `auth` `shared`; `account_login` of one renews the shared account (the login flow against its server), `account_logout` of one is refused (`shared`), `account_remove` leaves the shared login alone. Errors (`error` of `calendar_done` or `signin.error`): `bad_kind`, `bad_name`, `taken`, `bad_url`, `empty`, `not_found`, `not_keyring` (a password file or command), `in_config` (`account_remove` of a config account), `keyring`, `store`, `bad_request`, `cancelled`, `timed_out`, `no_flow`, `other_origin`, `shared`, `no_shared`, `no_user`, and the sync kinds (`auth`, `network`, …). `account_test` (nothing saved) shows in `state.calendar.check`: `{"account","step":"checking"|"done","ok","warn":"unchecked"|null,"server":"Nextcloud 30.0.2"|"CalDAV","latency_ms","problem"}`, `problem` a kit kind (`tls`, `dns`, `connection`, `timeout`, `network`, `not_found`, `login_page`, `auth`, `wrong_kind`, `server`, `bad_url`). `account_login` signs one in again (Nextcloud: the login flow unless a `password` is given; CalDAV: `password`, `username` defaults to the account's). `account_answer` passes `address`, `code`, or `field`+`secret` to the running sign-in; `account_cancel` ends it. `account_logout` removes the keyring entry; `account_remove` (app accounts only) removes the account, its password and its cache.

`state.calendar` adds (106) per account `kind` (`nextcloud` when its `url` holds `/remote.php/dav`, else `caldav`), `url`, `host`, `source` (`config`|`app`), `locked` (the config's fields), `managed_by` (`calendar.toml`, `config.toml`), `adopted`, `login` (`ok`, `needed`: no password yet, "Sign in needed", or a sync's `no_password`; `expired`: a sync's `auth`) and `auth` (`device`, `password`, `file`); every account is listed, also while the calendar is off (`status` `off`) or before its first sync (`never`); and `signin` (`null` or the kit's view: `account`, `step` `checking`|`browser`|`done`|`error`, `url`, `error`, `server`) and `check` (above). While `private` is not `none`, `url`, `host` and `signin.url` are empty. The daemon's mirror never has `url`, `host`, `signin` or `check` (`CalendarInfo::for_host`).
