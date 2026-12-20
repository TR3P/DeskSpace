# Third-party notices

The default Desk Space package is framework-dependent and does not redistribute the .NET runtime. It requires the separately installed Microsoft .NET 10 Runtime, which has its own [license](https://github.com/dotnet/runtime/blob/main/LICENSE.TXT) and [third-party notices](https://github.com/dotnet/runtime/blob/main/THIRD-PARTY-NOTICES.TXT).

Desk Space calls native Windows APIs provided by Windows. Native desktop icons shown through those APIs belong to their respective publishers and are not part of the Desk Space distribution.

The repository includes the supplied Desk Space artwork. The copyright holder must confirm the right to distribute that artwork and all contributed source under MIT before publishing.

If distributing a self-contained build, preserve all .NET runtime and third-party notices applicable to the redistributed components. The optional self-contained portable workflow embeds and distributes the exact runtime pack license and notices alongside the executable. The pre-existing SignPath release workflow remains specific to the framework-dependent build.
