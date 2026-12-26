# Custom photo wallpapers (2.2.173)
1. Connect your phone and LG TV to the same private Wi-Fi or home LAN.
2. In Luma Extended, open **Settings → Wallpaper → Photos → Upload / manage custom photos**.
3. Scan the QR code with your phone camera. Choose a JPEG, PNG or WebP, give it a name and select Fill (centre crop) or Fit (black bars).
4. Preview the image and choose **Upload and apply**. Choose Done on the TV when finished.
5. Select any saved photo from the TV gallery. Reopen the QR page to rename, delete or apply custom photos.

The phone prepares a 1920×1080 JPEG. The TV validates dimensions and size, re-encodes the image, and stores a small thumbnail. Up to 12 custom photos are kept in a private app-data subdirectory next to preferences; no stock wallpaper is replaced. Images are not sent to a cloud service. The local HTTP link uses a random session token and expires after five minutes or when you leave the upload screen, with in-flight transfers allowed to finish. Use it only on a trusted home network; local HTTP is not encrypted. Some guest Wi-Fi networks block communication between devices. Deleting the active photo returns to the default photo. App data removal may delete custom photos.
