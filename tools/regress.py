"""Regression check for LARP Winner: one play session measured, and compared with an earlier one.

    py -I tools/regress.py record <scene> [--log play.log] [--csv frames.csv] [--note "..."]
    py -I tools/regress.py compare <scene> [--base N] [--with N]
    py -I tools/regress.py list

`record` reads a finished session's play log (the newest, unless --log names one) and writes what
it measured to tools/regress-records/<scene>/<time>.json. `compare` puts the two newest records of
a scene side by side (or the ones --base / --with pick: 1 is the newest) and marks what got worse.

Everything is read from what the port logged; nothing is estimated. Where a figure was not logged
it is absent from the record and shown as "-", never filled in.

  average fps          every per-second line "X fps, Y ms/frame" of gameplay (seconds with fewer than
                       MIN_DRAWS draws a frame are loading screens and menus, and are left out)
  1% / 0.1% low, P99   from the per-frame CSV (--csv; play with LARP_FRAME_CSV=<file> in
                       extra-env.txt). Without a CSV: P99 from the "frame times:" lines
                       (LARP_FRAME_TIMES=1), the median of each second's P99, and no lows.
  memory               the once-a-minute "memory:" lines: first, last, most, and the rise per minute
                       over the second half of the session, for sessions of 20 minutes or more (a leak shows
                       there, loading does not)
  long frames          frames of 120 ms or more the port caught (stall stacks)
  not drawn            seconds with a draw or dispatch dropped for want of a host pipeline
  crash                whether the log ends in an orderly way, device removals, panics, and entries
                       the crash record (crashes.log) gained during the session
"""

import argparse
import csv
import json
import os
import re
import statistics
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECORDS = HERE / "regress-records"
LOGS = Path(os.environ.get("APPDATA", "")) / "GimzzyLarp" / "logs"
DATA = Path(os.environ.get("APPDATA", "")) / "GimzzyLarp" / "data"
MIN_DRAWS = 500

STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)")
FPS = re.compile(r"larp_gpu::host: ([\d.]+) fps, ([\d.]+) ms/frame .*?, (\d+) draws/frame; dropped per frame: (\d+)")
TIMES = re.compile(r"frame times: (\d+) frames, median ([\d.]+) ms, p95 ([\d.]+), p99 ([\d.]+), longest ([\d.]+)")
MEMORY = re.compile(r"memory: the game (\d+) MB RAM, (\d+) MB RAM free on the PC; video memory (\d+) of (\d+) MB, (\d+) MB shared")
LONG = re.compile(r"stall stacks \(short\): present \d+: frame running ([\d.]+) ms")
BUILD = re.compile(r"larp: (larp-winner [^:]+):")


def when(line):
    m = STAMP.match(line)
    return datetime.strptime(m.group(1), "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc) if m else None


def percentile(sorted_values, q):
    return sorted_values[round((len(sorted_values) - 1) * q)]


def slope_per_minute(points):
    """Least squares over (minutes, MB); None under three points."""
    if len(points) < 3:
        return None
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    den = sum((x - mx) ** 2 for x in xs)
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / den if den else None


def read_log(path):
    first = last = None
    seconds, p99s, memory, long_frames = [], [], [], []
    build = None
    flags = {"ended_in_order": False, "device_removed": 0, "panics": 0, "errors": 0, "refused_pipelines": 0}
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            at = when(line)
            if at:
                first = first or at
                last = at
            if (m := FPS.search(line)):
                seconds.append((float(m[1]), float(m[2]), int(m[3]), int(m[4])))
            elif (m := TIMES.search(line)):
                p99s.append(float(m[4]))
            elif (m := MEMORY.search(line)) and at:
                memory.append((at, int(m[1]), int(m[2]), int(m[3]), int(m[4]), int(m[5])))
            elif (m := LONG.search(line)):
                long_frames.append(float(m[1]))
            elif build is None and (m := BUILD.search(line)):
                build = m[1]
            if "title: ending" in line or "title: suspending" in line:
                flags["ended_in_order"] = True
            if "device removed" in line or "0x887A0005" in line or "0x887A0006" in line:
                flags["device_removed"] += 1
            if "panicked at" in line:
                flags["panics"] += 1
            if " ERROR " in line[:60]:
                flags["errors"] += 1
            if "host pipeline: refused" in line:
                flags["refused_pipelines"] += 1
    if first is None:
        sys.exit(f"{path}: no log lines with a time")
    play = [s for s in seconds if s[2] >= MIN_DRAWS]
    record = {
        "log": str(path),
        "build": build,
        "began_utc": first.isoformat(),
        "minutes": round((last - first).total_seconds() / 60, 1),
        "gameplay_seconds": len(play),
    }
    if play:
        frames = sum(s[0] for s in play)
        record["average_fps"] = round(frames / len(play), 1)
        record["lowest_second_fps"] = round(min(s[0] for s in play), 1)
        record["draws_per_frame"] = round(statistics.fmean(s[2] for s in play))
        record["seconds_with_draws_dropped"] = sum(1 for s in play if s[3] > 0)
    if p99s:
        record["p99_ms_median_of_seconds"] = round(statistics.median(p99s), 1)
    record["long_frames"] = len(long_frames)
    if long_frames:
        record["longest_frame_ms"] = round(max(long_frames), 1)
    if memory:
        t0 = memory[0][0]
        record["ram_mb"] = {"first": memory[0][1], "last": memory[-1][1], "most": max(m[1] for m in memory)}
        record["vram_mb"] = {"first": memory[0][3], "last": memory[-1][3], "most": max(m[3] for m in memory),
                             "budget_last": memory[-1][4]}
        record["pc_ram_free_mb_least"] = min(m[2] for m in memory)
        half = memory[len(memory) // 2:]
        # Under ten minutes of it the rise is loading and streaming, not a leak: not recorded.
        if (half[-1][0] - half[0][0]).total_seconds() >= 600:
            for name, column in (("ram_rise_mb_per_min", 1), ("vram_rise_mb_per_min", 3)):
                rise = slope_per_minute([((m[0] - t0).total_seconds() / 60, m[column]) for m in half])
                if rise is not None:
                    record[name] = round(rise, 1)
    record.update(flags)
    record["crash_records"] = crash_records(first, last)
    return record


def crash_records(first, last):
    """Entries the port's crash records gained while the session ran."""
    found = 0
    if not DATA.is_dir():
        return None
    for path in DATA.glob("*/crashes.log"):
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                m = re.match(r"unix time (\d+)", line)
                if m and first.timestamp() - 5 <= int(m[1]) <= last.timestamp() + 60:
                    found += 1
    return found


def read_csv(path):
    """The per-frame CSV (frame,elapsed_ms,frame_ms,draws): gameplay frames' times."""
    times = []
    with open(path, newline="", encoding="utf-8", errors="replace") as f:
        for row in csv.DictReader(f):
            try:
                ms, draws = float(row["frame_ms"]), int(float(row["draws"]))
            except (KeyError, ValueError, TypeError):
                continue
            if draws >= MIN_DRAWS and ms > 0:
                times.append(ms)
    if len(times) < 1000:
        return {"csv_frames": len(times)}
    times.sort()
    worst = times[::-1]
    low = lambda share: round(1000 / statistics.fmean(worst[: max(1, int(len(worst) * share))]), 1)
    return {
        "csv": str(path),
        "csv_frames": len(times),
        "csv_average_fps": round(1000 / statistics.fmean(times), 1),
        "low_1_percent_fps": low(0.01),
        "low_0_1_percent_fps": low(0.001),
        "p99_ms": round(percentile(times, 0.99), 2),
        "p999_ms": round(percentile(times, 0.999), 2),
    }


def newest_log():
    path = LOGS / "play.log"
    if not path.is_file():
        sys.exit(f"no play log at {path}; name one with --log")
    return path


def records_of(scene):
    return sorted((RECORDS / scene).glob("*.json"), reverse=True)


# (key, label, which way is worse, how much change is worth a mark)
ROWS = [
    ("build", "build", None, None),
    ("minutes", "session, minutes", None, None),
    ("gameplay_seconds", "gameplay seconds", None, None),
    ("average_fps", "average fps", "down", 0.03),
    ("csv_average_fps", "average fps (CSV)", "down", 0.03),
    ("low_1_percent_fps", "1% low fps", "down", 0.05),
    ("low_0_1_percent_fps", "0.1% low fps", "down", 0.08),
    ("p99_ms", "P99 frame time, ms", "up", 0.05),
    ("p999_ms", "P99.9 frame time, ms", "up", 0.08),
    ("p99_ms_median_of_seconds", "P99 ms (median of seconds)", "up", 0.05),
    ("lowest_second_fps", "lowest second, fps", "down", 0.10),
    ("draws_per_frame", "draws a frame", None, None),
    ("long_frames", "frames of 120 ms or more", "up", 0.25),
    ("longest_frame_ms", "longest frame, ms", "up", 0.25),
    ("seconds_with_draws_dropped", "seconds with draws dropped", "up", 0.0),
    ("refused_pipelines", "shaders the driver refused", "up", 0.0),
    ("ram_mb.most", "RAM most, MB", "up", 0.10),
    ("ram_rise_mb_per_min", "RAM rise, MB/min (2nd half)", "up", None),
    ("vram_mb.most", "VRAM most, MB", "up", 0.10),
    ("vram_rise_mb_per_min", "VRAM rise, MB/min (2nd half)", "up", None),
    ("pc_ram_free_mb_least", "PC RAM free, least MB", "down", 0.25),
    ("errors", "errors logged", "up", 0.0),
    ("device_removed", "device removed lines", "up", 0.0),
    ("panics", "panics", "up", 0.0),
    ("crash_records", "crash records", "up", 0.0),
    ("ended_in_order", "ended in order", None, None),
]


def value(record, key):
    for part in key.split("."):
        record = record.get(part) if isinstance(record, dict) else None
    return record


def worse(base, new, way, margin):
    if way is None or not all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in (base, new)):
        return False
    if margin is None:  # a rate that should not be positive: marked past 5 MB a minute and above the base
        return new > 5 and new > base + 2
    change = new - base if way == "up" else base - new
    return change > abs(base) * margin and change > 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    rec = sub.add_parser("record")
    rec.add_argument("scene")
    rec.add_argument("--log", type=Path)
    rec.add_argument("--csv", type=Path)
    rec.add_argument("--note", default="")
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("scene")
    cmp_.add_argument("--base", type=int, default=2)
    cmp_.add_argument("--with", dest="new", type=int, default=1)
    sub.add_parser("list")
    args = parser.parse_args()

    if args.command == "list":
        for scene in sorted(p for p in RECORDS.glob("*") if p.is_dir()):
            print(f"{scene.name}: {len(list(scene.glob('*.json')))} records")
        return
    if args.command == "record":
        if not re.fullmatch(r"[a-z0-9-]+", args.scene):
            sys.exit("a scene's name is lower-case letters, digits and dashes (night-city-drive)")
        record = read_log(args.log or newest_log())
        if args.csv:
            record.update(read_csv(args.csv))
        record["scene"], record["note"] = args.scene, args.note
        out = RECORDS / args.scene
        out.mkdir(parents=True, exist_ok=True)
        path = out / (record["began_utc"].replace(":", "").replace("+0000", "Z")[:17] + ".json")
        path.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        for key, label, _, _ in ROWS:
            v = value(record, key)
            print(f"  {label:32} {'-' if v is None else v}")
        print(f"written: {path}")
        return
    found = records_of(args.scene)
    if len(found) < max(args.base, args.new):
        sys.exit(f"{args.scene}: {len(found)} record(s); compare needs two (record the scene before and after a change)")
    base = json.loads(found[args.base - 1].read_text(encoding="utf-8"))
    new = json.loads(found[args.new - 1].read_text(encoding="utf-8"))
    print(f"{args.scene}: {found[args.base - 1].stem} (base) against {found[args.new - 1].stem}")
    marks = 0
    for key, label, way, margin in ROWS:
        b, n = value(base, key), value(new, key)
        if b is None and n is None:
            continue
        mark = "  WORSE" if worse(b, n, way, margin) else ""
        marks += bool(mark)
        show = lambda v: "-" if v is None else str(v)
        print(f"  {label:32} {show(b):>22} {show(n):>22}{mark}")
    print(f"{marks} figure(s) marked worse." if marks else "nothing marked worse.")
    if base.get("gameplay_seconds", 0) < 120 or new.get("gameplay_seconds", 0) < 120:
        print("note: under two minutes of gameplay in one of them; the difference between two runs of the same build is larger than that.")
    sys.exit(1 if marks else 0)


if __name__ == "__main__":
    main()
