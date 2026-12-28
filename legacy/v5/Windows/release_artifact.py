# MIT License - Copyright (c) 2026 eripum9

def contains_pillow(archive):
    pyz = archive.open_embedded_archive("PYZ.pyz")
    return any(name == "PIL" or name.startswith("PIL.") for name in pyz.toc) or any(
        name.replace("\\", "/").startswith("PIL/") for name in archive.toc
    )


def packaged_pillow_present(executable):
    from PyInstaller.archive.readers import CArchiveReader

    return contains_pillow(CArchiveReader(str(executable)))
