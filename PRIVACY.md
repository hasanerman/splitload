# splitload privacy policy

last updated: 2026-11-29

splitload is a desktop download manager with a browser extension. this policy covers both.

## what the extension reads

when a download starts in your browser, or when you pick "download with splitload" from the right click menu, the extension reads:

- the address (url) of the file
- the page the download came from (referrer)
- the cookies your browser holds for that one address, so downloads that need a login keep working
- your browser's user agent string

the extension does not read pages you visit, your history, form data or anything else.

## where that data goes

only to the splitload app on the same computer, through the browser's native messaging channel. it never leaves your computer through splitload. there is no splitload server, no account, no analytics, no ads and no tracking.

the app then downloads the file directly from the site that hosts it, sending the cookies and referrer above only to that site, the same way your browser would. if the site redirects to another domain, cookies are not forwarded.

## what is stored

- the extension stores one setting: whether it should take over downloads (on or off).
- the app stores your download list (addresses, file names, sizes, progress, and the request headers needed to resume a paused download) in its own folder on your computer. removing a download from the list deletes its entry.

## sharing

splitload does not sell, share or transfer your data to anyone.

## contact

questions or requests: open an issue at https://github.com/hasanerman/internet-download/issues
