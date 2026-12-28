# Custom duplicate-file icons

Add an icon here named after the file extension, for example `txt.svg`,
`py.png`, or `pdf.ico`. The next `cargo run` bundles new or changed icons into
the application. SVG is preferred, then PNG, then ICO when more than one format
exists for an extension. Icons should have a transparent background and a
square aspect ratio. Invalid or unsupported icons fall back to the built-in
file-type icon.
