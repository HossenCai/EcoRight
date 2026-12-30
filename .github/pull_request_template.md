## What this changes

<!-- One or two sentences. Link the issue if there is one: "Closes #123". -->

## Why

<!-- The problem, not the patch. -->

## How I tested it

- [ ] `cargo test --workspace`
- [ ] `node --check web/assets/app.js` and `web/admin/admin.js`
- [ ] `(cd mobile/ecoright-mobile && npx tsc --noEmit)`
- [ ] Ran the change in the app / against a live backend

## Checklist

- [ ] Commits are signed off (`git commit -s`, DCO — see CONTRIBUTING.md)
- [ ] No `.env`, keys, keystores, user images or `dataset/` output included
- [ ] No new third-party service, analytics SDK or tracking script
- [ ] Policy text (bin names, categories, guidance) stays in `rules/`, not in code
- [ ] API changes update `docs/API.md` and `docs/en/API.md`
- [ ] Rule changes still parse: `cargo test -p ecoright-api rules`
