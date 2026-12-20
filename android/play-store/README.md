# Google Play materials

Everything needed to file KiPass in Google Play Console.

| What | File or answer |
| --- | --- |
| App bundle | Build with `./gradlew :app:bundlePlayRelease` in `android/` → `app/build/outputs/bundle/playRelease/app-play-release.aab` |
| Package name | `org.kipass.android` (permanent) |
| App icon 512×512 | `icon-512.png` |
| Feature graphic 1024×500 | `feature-graphic.png` (source: `artwork.vectorcraft`) |
| Phone screenshots | `screenshots/` (made with a test database, no real data) |
| Title, short and full description (en, ru, fr) | `listing.md` |
| Privacy policy URL | https://github.com/Mourat/kipass/blob/master/docs/PRIVACY.md |
| Category | Tools (or Productivity) |
| Contact | the developer's email, website https://github.com/Mourat/kipass |

## App signing

Use Play App Signing with the existing key (`android/kipass-release.jks`, alias `kipass`), so the Play and GitHub builds are the same app: Play Console → App integrity → "Use existing app signing key from Java keystore", export it with Google's PEPK tool. The key file and its password never go into the repository or any chat.

## App content answers

- **Ads:** no ads.
- **App access:** all functionality is available without special access. There is no login; the reviewer can tap "Create new database" on the first screen and choose any master password.
- **Target audience:** 18 and over. Not designed for children.
- **Content rating (IARC):** category Utility / Productivity. No violence, sexual content, profanity, drugs, gambling. No user-generated content shared with others, no communication between users, no location sharing, no purchases.
- **Data safety:**
  - Does the app collect or share user data? **No.** (Everything stays on the device or in the file the user chose; the app has no internet permission.)
  - Is data encrypted in transit? Not applicable (no data leaves the device through the app).
  - Can users request deletion? Not applicable; uninstalling removes the app's own data, the database file belongs to the user.
- **Government app:** no. **Financial features:** no. **Health:** no. **News:** no.
- **Permissions to explain:**
  - Autofill service (`BIND_AUTOFILL_SERVICE`): offers the user's saved logins to other apps and browsers; fills only after the user picks an entry.
  - Biometric (`USE_BIOMETRIC`): fingerprint unlock of the database.
  - Foreground service (`shortService`): keeps the 30-second timer that clears a copied password from the clipboard.
  - Camera: none. QR codes are read by the Google Play services code scanner, which runs outside the app.
- **Uses the name KeePass:** KiPass is compatible with KeePass files; the description says so and does not claim to be KeePass. If a reviewer objects to "KeePass" in the title, use "KiPass Password Manager".

## Testing before production

New personal developer accounts must run a closed test with at least 12 testers for 14 days in a row before they can publish to production.

## Release notes for the first version

- en: First release on Google Play.
- ru: Первая версия в Google Play.
- fr : Première version sur Google Play.
