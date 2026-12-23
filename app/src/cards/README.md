# Invitation card templates

A template is one SVG, 750 × 1000. The app replaces these and draws the result
as an image, so scripts and external files do not work in it.

- `{{headline}}`, `{{note1}}`, `{{note2}}`: the organizer's words
- `{{title1}}`, `{{title2}}`, `{{title3}}`: the tournament name, wrapped
- `{{date}}`, `{{city}}`, `{{time}}`, `{{organizer}}`: from the settings
- `{{accent}}`: the chosen colour, `#rrggbb`
- `{{qr:x,y,size}}`: where the registration QR code goes

Put no fixed words in a template, so that it works in every language.

## Contributing

Add your file here and open a pull request. It must be your own work: templates
are published under the licence of this repository. Anyone can also load a file
in the app without contributing it.
