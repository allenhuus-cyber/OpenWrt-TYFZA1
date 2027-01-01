#!/usr/bin/env python3
"""Mirror a directory tree like `rsync -a --checksum --delete`, but never
refresh the mtime of unchanged files or directories.

OpenWrt's build stamps hash mtimes (find_md5, kernel .prepared_<md5>,
package scan stamps), so re-copying or re-timing identical overlay files on
every CI run forces full kernel rebuilds. This script only touches entries
whose content or link target actually differs.
"""
import os
import stat
import sys


def same_content(a, b):
    try:
        sa = os.lstat(a)
        sb = os.lstat(b)
    except OSError:
        return False
    if stat.S_ISLNK(sa.st_mode) or stat.S_ISLNK(sb.st_mode):
        return False
    if not stat.S_ISREG(sa.st_mode) or not stat.S_ISREG(sb.st_mode):
        return False
    if sa.st_size != sb.st_size:
        return False
    with open(a, 'rb') as fa, open(b, 'rb') as fb:
        while True:
            ca = fa.read(1 << 16)
            cb = fb.read(1 << 16)
            if ca != cb:
                return False
            if not ca:
                return True


def atomic_copy(src, dst, mode):
    tmp = dst + '.ci-sync-tmp'
    with open(src, 'rb') as fi, open(tmp, 'wb') as fo:
        while True:
            chunk = fi.read(1 << 16)
            if not chunk:
                break
            fo.write(chunk)
    os.chmod(tmp, mode)
    os.replace(tmp, dst)


def sync(src, dst):
    changed = 0
    src_dirs = set()
    src_entries = set()

    for root, dirs, files in os.walk(src):
        rel = os.path.relpath(root, src)
        rel = '' if rel == '.' else rel
        dst_dir = dst if not rel else os.path.join(dst, rel)
        if rel:
            src_dirs.add(rel)
        if not os.path.isdir(dst_dir):
            os.makedirs(dst_dir, exist_ok=True)
            changed += 1
        for name in dirs:
            src_entries.add(os.path.join(rel, name) if rel else name)
            s = os.path.join(root, name)
            d = os.path.join(dst_dir, name)
            if os.path.islink(s):
                target = os.readlink(s)
                if not os.path.islink(d) or os.readlink(d) != target:
                    if os.path.lexists(d):
                        remove(d)
                    os.symlink(target, d)
                    changed += 1
            elif os.path.islink(d) and not os.path.isdir(d):
                os.unlink(d)
                changed += 1
        for name in files:
            src_entries.add(os.path.join(rel, name) if rel else name)
            s = os.path.join(root, name)
            d = os.path.join(dst_dir, name)
            if os.path.islink(s):
                target = os.readlink(s)
                if not os.path.islink(d) or os.readlink(d) != target:
                    if os.path.lexists(d):
                        remove(d)
                    os.symlink(target, d)
                    changed += 1
                continue
            mode = stat.S_IMODE(os.stat(s).st_mode)
            if os.path.islink(d) or os.path.isdir(d):
                remove(d)
                same = False
            else:
                same = same_content(s, d)
            if not same:
                atomic_copy(s, d, mode)
                changed += 1

    # Delete entries in dst that are not in src (deepest first).
    for root, dirs, files in os.walk(dst, topdown=False):
        rel = os.path.relpath(root, dst)
        rel = '' if rel == '.' else rel
        for name in files + dirs:
            key = os.path.join(rel, name) if rel else name
            p = os.path.join(root, name)
            if os.path.islink(p):
                if key not in src_entries:
                    os.unlink(p)
                    changed += 1
                continue
            if os.path.isdir(p):
                if key not in src_dirs and key not in src_entries:
                    try:
                        os.rmdir(p)
                        changed += 1
                    except OSError:
                        pass
            elif key not in src_entries:
                os.unlink(p)
                changed += 1
    return changed


def remove(path):
    if os.path.islink(path) or not os.path.isdir(path):
        os.unlink(path)
    else:
        import shutil
        shutil.rmtree(path)


def main():
    if len(sys.argv) != 3:
        sys.exit('Usage: sync_overlay_tree.py SRC DST')
    src, dst = sys.argv[1], sys.argv[2]
    if not os.path.isdir(src):
        sys.exit(f'Source directory missing: {src}')
    changed = sync(src.rstrip('/\\'), dst.rstrip('/\\'))
    print(f'synced {src} -> {dst} ({changed} entries changed)')


if __name__ == '__main__':
    main()
