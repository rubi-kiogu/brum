# Hosting Brum's web build in a page

A page can run Brum's web build and act as its file system: it opens files in the app, and
it stores what the app saves and exports, which would otherwise be browser downloads. The
messages are the contract every Craft app's web build speaks, from
[`craft-web-host`](https://github.com/storytold/craft-libs/tree/main/crates/web-host)
(storytold/craft-libs#358), with the `brum:` prefix. Brum's side is
`apps/brum-web/src/host.rs`.

The page command API, `window.brum` (`apps/brum-web/src/api.rs`, from
[`craft-web-api`](https://github.com/storytold/craft-libs/tree/main/crates/web-api)), sits beside
these messages and drives the app by its commands.

## Turning it on

Hosting is opt-in. Without either switch, nothing changes: saves and exports download as usual.

- **In a frame:** load the app with `?host=parent` in an `<iframe>` on the page's own origin.
  Messages go through `postMessage`. Only the parent window is heard and answered, and only when
  it is on the same origin: with a parent on another origin, or no parent at all, the app runs
  as if unhosted.
- **In the page's own document:** put `data-host="page"` on the app's canvas
  (`<canvas id="brum_canvas" data-host="page">`). Messages are `CustomEvent`s of the
  message's type dispatched on the canvas, the fields in `detail`; they don't bubble. If the app
  loses its graphics and starts again, it runs on a new canvas with the same `id` and
  `data-host`, so a page dispatches to `document.getElementById("brum_canvas")` each time,
  and hears the app's messages with a capturing listener on the document
  (`document.addEventListener("brum:save", listener, true)`), which hears either canvas.

`?host=parent` wins when both are given.

## Messages

| Type | Direction | Fields | Meaning |
|---|---|---|---|
| `brum:ready` | app → host | `version`, `appVersion`, `file: false` | the app runs: send a file now |
| `brum:open` | host → app | `name`, `bytes` | open this file |
| `brum:save` | app → host | `name`, `bytes`, `saveAs: false` | a file the app would download: store it |
| `brum:dirty` | app → host | `dirty` | whether any open document has unsaved changes |
| `brum:failed` | app → host | `error` | the app couldn't start or gave up on its graphics, or a message from the host was refused |

- **Opening.** `bytes` is an `ArrayBuffer` or a `Uint8Array`. Brum reads bytes, so `ready`
  says `file: false`: a `brum:open` with `file` (a `File` or `Blob`), even beside `bytes`,
  is refused with `brum:failed`, and one with neither isn't heard. One over 512 MiB, by the
  data's own length, is refused the same way before it is copied into the app, and so is one the
  app hasn't the memory to copy or whose bytes it couldn't read (a `Uint8Array` whose buffer was
  transferred away or shrank past it). An `ArrayBuffer` already transferred away isn't heard. The `name` is
  cleaned of folders and control characters, and its extension chooses how the file is read
  (`.svg`, `.pdf`, `.ai`, `.brum`, …), so one without a name, or whose name cleans to
  nothing, is refused too. The file opens as `window.brum.openFile`
  opens one, as the page's script: what needs the person (installing a plug-in) still waits for
  them. A file that can't be read shows its error in the app; the host isn't told. The opened
  document has no file of its own, so its first Save asks for a name and a format.
- **Saving.** Every file the app would otherwise download comes as `brum:save`: Save,
  Save As, Save a Copy and exports alike, each under its own name (`logo.brum`,
  `logo.png`), with `saveAs: false`; the host tells them apart by name. A save is done once it is
  posted: Brum sends no `id` and waits for no `saved`, so the document counts as saved
  even if the host later fails to store it. With `?host=parent` the bytes come as a transferred
  `ArrayBuffer`. A page script that turns on `window.brum.captureDownloads(true)` takes
  the files first; those aren't posted.
- **Unsaved changes.** `dirty` is sent when it changes (the first frame sends `false`, and in page
  mode the first frame after a graphics restart sends it again), also while the tab is hidden.
- **Once.** `ready` is sent once: if the app loses its graphics and starts again, its documents
  stay and `ready` isn't sent again (in page mode `dirty` is, as above). If it can't start again,
  it sends `failed`, whose `error` says whether the unsaved changes are kept in the browser for a
  reload to get back.
- **The rest of the contract.** `host`, `fonts`, `saved` and `handoff-done` change nothing
  (Brum doesn't take host fonts), and an
  `attach-pdf` is answered with `failed` (open a PDF with `brum:open`); one missing a
  field the contract requires (`bytes`, a whole `page` from 1, three `insertion` numbers, a
  positive `width` and `height`), or carrying a `file` (even beside `bytes`), isn't heard.

## An example host

```html
<iframe id="editor" src="/brum/index.html?host=parent"></iframe>
<script>
  const editor = document.getElementById("editor");
  window.addEventListener("message", async (event) => {
    if (event.source !== editor.contentWindow || event.origin !== location.origin) return;
    const message = event.data;
    switch (message.type) {
      case "brum:ready": {
        const bytes = await (await fetch("/files/logo.svg")).arrayBuffer();
        editor.contentWindow.postMessage({ type: "brum:open", name: "logo.svg", bytes }, location.origin, [bytes]);
        break;
      }
      case "brum:save":
        await fetch(`/files/${encodeURIComponent(message.name)}`, { method: "PUT", body: message.bytes });
        break;
      case "brum:dirty":
        document.title = message.dirty ? "• Logo" : "Logo";
        break;
      case "brum:failed":
        console.error(message.error);
        break;
    }
  });
</script>
