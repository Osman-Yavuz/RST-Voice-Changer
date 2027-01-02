# RST-Voice-Changer

**English** | [Türkçe](README.tr.md) | [Website](https://rstvoicechanger.app/)

A free, open source, real-time voice changer for Discord and games. Written in Rust, for Windows 10 and 11. Linux and macOS versions are planned.

<p align="center">
  <a href="https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe"><img src="docs/download.svg" alt="Download for Windows (setup program)" width="420"></a>
</p>

![RST-Voice-Changer window: the Girl voice is selected and its cartoon face moves its mouth as you speak](docs/screen.png)

## What it does

- **17 voices:** Girl, Child, Deep, High, Giant, Chipmunk, Robot, Radio, Cave, Monster, Alien, Ghost, Choir, Underwater, Megaphone, Mountain and Grandpa.
- **Girl and Child adapt to you.** They listen to the pitch of your voice, so deep and high voices both end up in the right place.
- **Settings for every voice:** pitch, character and three settings of its own, such as echo and distortion for Megaphone.
- **Microphone tab (since 0.3.0):** noise and room echo reduction, up to 30 dB of boost, steady level, a ten-band equalizer and eight ready-made settings. It also works without an effect.
- **Speakers tab (since 0.3.0):** an equalizer for everything your PC plays, 22 ready-made settings, 23 environments, bass, clearer speech, night mode, surround and karaoke.
- **Hear myself** plays your changed voice in your headphones.
- **Shortcuts** for mute and effect on/off work while your game is in front.
- The interface is in English and Turkish.

| Microphone | Speakers |
| --- | --- |
| ![Microphone tab: ten-band equalizer and clean-up sliders](docs/microphone.png) | ![Speakers tab: equalizer, ready-made settings, environments and karaoke](docs/speakers.png) |

It does not clone or imitate real people. Your voice is changed with fixed calculations; only the noise reduction uses a small ready-made neural network, and it runs on your PC.

## Install

1. Download [the setup program](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe) and open it.
2. If Windows says "Windows protected your PC", that is because the program is not code signed yet. If you downloaded it from this page, choose "More info", then "Run anyway". If you are not sure, [check the file first](#check-your-download).
3. Leave "Install VB-CABLE too" ticked. At the end the VB-CABLE window opens and Windows asks for administrator permission. Press "Install Driver", then close that window.

VB-CABLE is the virtual audio cable that carries your voice to Discord and games. It is not our program: [VB-Audio](https://www.vb-cable.com) makes it and it is closed source. VB-CABLE is a donationware, all participations are welcome.

To run without installing, download the [zip file](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-windows-x64.zip), extract it and open `RST-Voice-Changer.exe`. In that case install VB-CABLE yourself from [its website](https://www.vb-cable.com).

## Use it in Discord, games and OBS

1. Choose your microphone in the program. The output becomes "CABLE Input" by itself.
2. In Discord, your game or OBS, choose **CABLE Output** as the microphone. If it is not in the list, close and reopen that program; if that does not help, restart the computer.
3. Pick a voice and talk.

While the program is closed, others cannot hear you through CABLE Output. Choose your own microphone again in Discord.

If your PC goes silent after installing VB-CABLE, Windows has switched its output to the cable. Choose your speakers or headphones again from the speaker icon next to the clock.

## Why you can trust it

- **Your voice stays on your computer.** It is never recorded and never sent anywhere.
- **One network connection.** At start it asks GitHub whether there is a new version. You can turn that off. All of it is in [`src/update.rs`](src/update.rs).
- **No account, no ads, no telemetry.**
- **Built in public.** GitHub builds the release files from the code in this repository and adds a signed record of their origin.

### Check your download

With [GitHub CLI](https://cli.github.com):

```powershell
gh attestation verify RST-Voice-Changer-Kurulum-x64.exe -R Osman-Yavuz/RST-Voice-Changer
```

If this fails, do not run the file. Do not turn off your antivirus. The only official places are this repository and [rstvoicechanger.app](https://rstvoicechanger.app/), whose download button gives you the file from here.

## Questions

**Does it work in my game?** It works with programs that let you choose a microphone, and it does not touch the game itself. We have not tested every game or anti-cheat.

**How much delay does it add?** The program shows its own estimate under the voice settings. It depends on your sound devices and on the voice; Girl and Child need more time than the others.

**What does the Speakers tab change on my PC?** It is off until you turn it on. While it is on, the default Windows output temporarily moves to an output you are not using, such as your monitor, and goes back when you turn it off. Without such an output it cannot work. It delays the sound by about 50 ms.

**How do I update or uninstall?** The program tells you about new versions but never downloads anything by itself. Open the new setup file; your settings stay. To uninstall, use Windows Settings > Apps.

## Security and licence

Report a vulnerability privately through [this form](https://github.com/Osman-Yavuz/RST-Voice-Changer/security/advisories/new). Details: [SECURITY.md](SECURITY.md) (Turkish).

[MIT](LICENSE). Third-party libraries: [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md)
