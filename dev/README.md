# Local demo application

```sh
npm run build:dev
```

Open **OfferSteps DEV.app** in this folder using Finder, or:

```sh
open "dev/OfferSteps DEV.app"
```

This is the local Apple silicon test app, not a distributable release. Its
distinct bundle identifier (`com.theandreyzakharov.offersteps.dev`) and
demo-only native feature provide isolated synthetic records. The DEV badge
is not available in the production app. Your normal OfferSteps database,
preferences and releases are not changed. DEV uses
`~/Library/Application Support/com.theandreyzakharov.offersteps.dev/`
with a separate WebView profile. The first launch populates synthetic records;
reopening or rebuilding keeps your edits to that DEV data. Native notification
banners are disabled in DEV. Close the DEV app before rebuilding it.

A fresh DEV database includes three fictional target roles, two résumé
versions per role, and six local sample PDFs. Some sample applications stay
unassigned so all four filter choices can be tested. To compare versions,
open **Analytics → Compare résumés** after selecting one version for that page.

On the first launch after upgrading a marked schema-11 DEV database, the app
adds the sample library and links unchanged original sample cards without replacing the
database or changing the cards’ existing fields. Deleted cards are not
recreated, and later launches do not repeat the enrichment. This applies
only to the DEV database. The normal app neither creates sample résumés nor
guesses links for existing free-text résumé labels.

The signed application contains its full source commit in
`Contents/Resources/OFFERSTEPS_DEV_BUILD.json`. Existing generated DEV apps
are replaced atomically only after verifying their identifier, provenance and
ad hoc signature. Older generated app bundles remain under local ignored
`dev/builds/`. The build never launches an application or touches its data.

Run `npm run release:all` for the three production packages, or
`npm run build:everything` to build DEV first and then all production
packages from the same clean commit. DEV assets never go into the
production archives. See [release instructions](../releases/) and
[local data guidance](../docs/data.md).
