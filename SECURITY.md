# Security

Tessitura reads files from sources it cannot trust. It is a security bug if a file makes it panic, hang, or read or write
memory it should not.

A DDS file reserves only the memory its bytes can fill. A small PNG or JPEG can describe a picture of up to 16,384 texels a
side, which can take 2 GB or more to decode, so check `image::shape_of` before you decode one from a stranger.

Report a security bug in private on GitHub: **Security**, then **Report a vulnerability**. Say which reader is affected,
what it did and how to make such a file. Attach only files you made yourself. Fixes are made on the latest commit of
`main`.
