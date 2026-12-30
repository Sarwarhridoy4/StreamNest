Name:           streamnest
Version:        __VERSION__
Release:        1%{?dist}
Summary:        Media downloader built with Rust, egui and yt-dlp
License:        MIT
URL:            https://github.com/Sarwarhridoy4/StreamNest
BuildArch:      x86_64
Recommends:     yt-dlp
Recommends:     ffmpeg

%description
StreamNest is a cross-platform desktop downloader for video, audio and playlist
items. It drives the external yt-dlp and ffmpeg binaries, tracks progress, speed
and ETA in real time, keeps an encrypted download history and manages the FFmpeg
installation flow.

%prep

%build

%install
rm -rf %{buildroot}
install -Dm755 %{stage}/streamnest %{buildroot}%{_bindir}/streamnest
install -Dm644 %{stage}/streamnest.desktop %{buildroot}%{_datadir}/applications/streamnest.desktop
install -Dm644 %{stage}/streamnest.png \
    %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/streamnest.png

%files
%{_bindir}/streamnest
%{_datadir}/applications/streamnest.desktop
%{_datadir}/icons/hicolor/512x512/apps/streamnest.png

%changelog
* Tue Dec 30 2025 Sarwar Hossain <https://github.com/Sarwarhridoy4> - __VERSION__-1
- Rust rewrite with egui/eframe and an external yt-dlp/ffmpeg engine
