## Export, import, print and slide show (from LumiMD ExportForm, ExportController, Pandoc, HwpExport, ClipboardHtml, HtmlToMarkdown, WebArticle, SlideShow).

menu-file-export = Export As
menu-file-export-key = T

action-file-export = Export...
action-file-export-key = E
action-file-export_pdf = Export to PDF...
action-file-export_pdf-key = P
action-file-export_html = Export to HTML...
action-file-export_html-key = H
action-file-export_hwpx = Export to Hangul (.hwpx)...
action-file-export_hwpx-key = E
action-file-export_docx = Export to Word (.docx)...
action-file-export_docx-key = W
action-file-export_pandoc = Export with Pandoc...
action-file-export_pandoc-key = N
action-file-open_url = Open from URL...
action-file-open_url-key = U

export-title = Export
export-copy = Copy
export-export = Export
export-folder = Folder
export-file_name = File name
export-open_after = Open after exporting
export-pick_folder = Choose an Export Folder
export-info_path = Saves to: { $path }
export-overwrite_title = Overwrite File
export-overwrite = "{ $name }" already exists. Overwrite it?
export-overwrite_ok = Overwrite
export-err_dir_empty = Enter a folder.
export-err_dir_relative = Enter the full path of the folder.
export-err_dir_missing = The folder does not exist.
export-err_name_empty = Enter a file name.
export-err_name_char = File names cannot contain { $ch }.
export-err_name_end = File names cannot end with a dot or a space.
export-err_name_reserved = This name is reserved by the system.
export-err_name_long = The file name is too long.
export-err_name_blocked = Cannot save with an executable file extension.
export-err_name_noext = Enter a file extension (e.g. .docx, .epub).
export-err_name_is_dir = A folder with this name already exists.
export-default_name = Document

export-kind-pdf = PDF File
export-kind-html = HTML File
export-kind-hwp = Hangul (.hwp)
export-kind-hwpx = Hangul (.hwpx)
export-kind-docx = Word Document (.docx)
export-kind-textpack = TextPack file (.textpack)
export-kind-pandoc = With Pandoc…
export-kind-inline = Inline-Style HTML
export-kind-plain = Plain HTML

export-note-pdf = Saves a PDF that looks like the preview (Korean fonts embedded).
export-note-html = Saves one HTML file with styles and images inside.
export-note-hwp = Saves a Hangul document (.hwp). Hangul is not needed.
export-note-hwpx = Saves a Hangul standard document (.hwpx). Images in the document folder are embedded; images that cannot be embedded (such as web images) remain as text.
export-note-docx = Saves a Word document. Neither Word nor Pandoc is needed.
export-note-textpack = Saves the text and its images in one zip file (TextBundle format). The open document stays as it is.
export-note-pandoc = Saves with Pandoc. The file extension picks the format (e.g. .epub, .odt).
export-note-inline = A fragment with styles in style attributes, for blog editors.
export-note-plain = A complete HTML document with a style tag, for HTML editors.

export-info_chars = { $chars } characters, copied as shown.
export-info_images = { $chars } characters. { $count } images become "그림 #N." placeholders — put the images on those lines after pasting.
export-preview_cut = The preview shows only the beginning.

export-working = Exporting…
export-saved = Saved: { $path }
export-failed = Could not export: { $message }
export-note_missing_images = { $count } images were not found and were left out.
export-note_math_failed = { $count } formulas could not be typeset and were kept as TeX.
export-note_hwpx_images = { $count } images remain as caption text.
export-note_docx_images = { $count } images could not be found and were left as caption text.
export-err_no_font = No Korean font found (Malgun Gothic, Noto Sans CJK KR, NanumGothic).
export-err_pdf = Could not make the PDF ({ $message }).
export-err_no_pandoc = Pandoc was not found.
export-pandoc_unknown_format = Pandoc does not know this file extension.
export-pandoc_timeout = Pandoc did not finish within 2 minutes.
export-pandoc_too_old = This Pandoc is too old. Version 2.15 or later (with --sandbox safe mode) is required; install a newer Pandoc yourself.
export-copied = Copied. Paste it into the target editor.
export-copied_images = Copied — { $count } images became "그림 #N." placeholders.
export-copied_as_text = Could not use the rich format, so the HTML was copied as text ({ $message }).

export-url-title = Open from URL
export-url-label = Address
export-url-hint = Opens only the main text of a web page as a new document. Private and internal addresses are not opened.
export-url-open = Open
export-url-bad = Enter an http:// or https:// address.
export-url-loading = Downloading: { $url }
export-url-status = Server responded { $status }
export-url-no_article = No main text was found.
export-url-failed = Could not open: { $message }
export-url-clear = Clear History
export-url-clear_confirm = Clear the list of previously opened addresses?
