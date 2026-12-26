# Nuvio playback destinations (experimental)

Luma Extended displays up to 20 titles per row from an unlocked Nuvio profile. It does not play content itself. Use devices and content you are authorised to access.

Open **Settings → Stacks → Nuvio Continue Watching (or Saved Library) → Playback destination**. Both Nuvio rows share the selected destination.

- **Native Nuvio:** opens the installed `space.nuvio.webos` application with a Nuvio title link in the webOS `contentTarget` launch parameter. Requires a version supporting [title deep links](https://github.com/NuvioMedia/NuvioTVSmart/issues/1144). Older Nuvio releases may open Home instead. Hardware handover testing is pending.
- **Android device (ADB):** launches the selected title and switches to the chosen HDMI input only after ADB reports success. The new Android address and HDMI controls override existing files; leaving them unset retains the previous setup and key files.
- **HDMI input only:** switches to the configured HDMI without ADB or any title link.
- **Custom webOS app:** select an installed app. Optionally enable Nuvio title linking if the app understands the `contentTarget` URI format; otherwise it simply opens the app. The selected app may ignore unsupported parameters.

## Android device setup

No ADB keys or Android setup are needed for native Nuvio, HDMI only or custom apps.

1. Connect the LG TV and Android box to the same trusted local network. Enable Android developer options and legacy TCP ADB debugging. Do not forward the ADB port through your router. TLS wireless debugging pairing is not supported.
2. On a computer with Android platform-tools, create a dedicated key using adb keygen luma_adbkey. Keep both generated key files private.
3. Launch Luma Extended once. Find its preferences.json directory (typically /media/developer/com.lunaextended.launcher/). Create a nuvio-adb directory inside it and securely transfer the two key files there.
4. In Playback destination choose Android device (ADB), select HDMI 1–4, then enter the Android box’s private IPv4 address or IP:port (default 5555). Existing host, hdmi and port text files are still supported as a fallback.
5. Match the owner/group of preferences.json. From that directory, as root on the TV:

       chown -R "$(stat -c '%u:%g' preferences.json)" nuvio-adb
       chmod 700 nuvio-adb
       chmod 600 nuvio-adb/*

6. In Stacks settings, link Nuvio, approve the code on your phone, and select an unlocked profile. The first launch may require accepting a debugging prompt on the Android box.

If launch fails, check the address, port, ADB approval, key ownership and HDMI file. Do not disable profile locks or Android authentication. Disable network debugging and revoke the dedicated key if no longer used.

## Privacy and limits

Account tokens are stored locally in nuvio-session.json with restricted permissions. Sign out to remove them; revoke account access separately if needed. Public IMDb IDs are sent to Cinemeta and Metahub for artwork and metadata, not Nuvio account tokens. Poster files can remain in the local nuvio-posters cache after sign-out. Never share preferences, keys or session files. The account endpoints may change; this is an independent experimental integration, not an official Nuvio client. Profile locks are not bypassed. Review the applicable terms and [API documentation](https://nuvio.tv/docs/server-api) before distribution.
