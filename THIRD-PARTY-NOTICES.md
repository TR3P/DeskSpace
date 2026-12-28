# Third-party notices

The public Desk Space distribution is a standalone Windows x64 executable built with Rust. It contains parts of the Rust standard library and the open-source packages listed in `Cargo.lock`, mainly the `windows` crates by Microsoft and `serde`. They are available under the MIT license, among others. `scripts/Build-Portable.ps1` collects the license of each one into `DeskSpace-NOTICES.txt`. Keep that file with the executable when you distribute it.

Desk Space calls native Windows APIs. Desktop icons and wallpapers belong to their respective publishers and are not distributed by Desk Space.

The project includes its own application artwork. Source and artwork are distributed under the repository MIT license subject to the copyright holder's rights.
