# Windows:
# pip install -U pypresence requests winrt-runtime winrt-Windows.Foundation winrt-Windows.Media.Control
# macOS:
# pip3 install -U pypresence requests
# Tuỳ chọn (nguồn lyric dự phòng NetEase): pip install -U syncedlyrics

import asyncio
import hashlib
import json
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote

import requests
from pypresence import AioPresence, ActivityType, StatusDisplayType

try:
    import syncedlyrics
except ImportError:
    syncedlyrics = None

MAC = sys.platform == "darwin"
WIN = sys.platform == "win32"
if WIN:
    from winrt.windows.media.control import (
        GlobalSystemMediaTransportControlsSessionManager as Manager,
    )

CLIENT_ID = "722347787085283418"

# Đồng bộ lyric
POLL_INTERVAL = 0.5   # kiểm tra vị trí bài hát và lyric mỗi 0.5 giây
LEAD = 1.5            # hiển thị lyric sớm hơn timestamp (giây)
MERGE_GAP = 4.0       # gộp các câu lyric trong khoảng cách dưới 4 giây
MAX_TEXT_LEN = 128    # giới hạn độ dài văn bản của Discord RPC
INSTRUMENTAL_TEXT = "♪♪♪"  # dòng 2 hiển thị lúc nhạc dạo / đoạn đệm
PREFER_EXPLICIT = True  # ưu tiên bản lyric Explicit (không bị che từ)

# Giới hạn gửi an toàn phía script; Discord vẫn có rate limit riêng.
MAX_UPDATES = 5
RATE_WINDOW = 20.0
MIN_UPDATE_INTERVAL = 1.5

INTERLUDE_GAP = 11.0   # hai câu cách nhau từ ngần này giây thì coi là có đoạn đệm
INTERLUDE_AFTER = 6.0  # giữ câu cũ thêm bao lâu rồi mới chuyển sang nhạc dạo
BASE_DIR = Path(__file__).resolve().parent
LOCAL_DIR = BASE_DIR / "lyrics"  # tự bỏ file "Tên bài - Nghệ sĩ.lrc" vào đây
CACHE_DIR = BASE_DIR / "cache"
MEMORY_CACHE = {}

JOIN = False  # True: nút Join; False: nút mở trang tìm bài hát

SYNCED_LINE_RE = re.compile(r"\[(\d+):(\d+(?:\.\d+)?)\](.*)")
CENSOR_RE = re.compile(
    r"\*{2,}|[A-Za-z]\*+[A-Za-z]|\b[A-Za-z]\*+(?=\s|$|[^\w*])|\[(?:bleep|censored)\]|\((?:bleep|censored)\)",
    re.IGNORECASE,
)
CLEAN_META_RE = re.compile(
    r"\b(?:clean|radio edit|censored|edited version|clean version)\b",
    re.IGNORECASE,
)
EXPLICIT_META_RE = re.compile(
    r"\b(?:explicit|uncensored|dirty)\b",
    re.IGNORECASE,
)


def merge_lyrics(lines, max_gap=MERGE_GAP, max_len=MAX_TEXT_LEN):
    """Gộp các dòng lyric trong khoảng cách dưới max_gap giây bằng dấu phẩy."""
    merged = []
    group_start = None
    group_texts = []

    def flush():
        nonlocal group_start, group_texts
        if group_start is not None:
            merged.append((group_start, ", ".join(group_texts)))
            group_start = None
            group_texts = []

    for timestamp, text in lines:
        clean_text = text.strip()
        if not clean_text:
            flush()
            merged.append((timestamp, ""))
            continue

        if group_start is None:
            group_start = timestamp
            group_texts = [clean_text]
            continue

        candidate = ", ".join([*group_texts, clean_text])
        if timestamp - group_start < max_gap and len(candidate) <= max_len:
            group_texts.append(clean_text)
        else:
            flush()
            group_start = timestamp
            group_texts = [clean_text]

    flush()
    return merged


def clean_search_title(title):
    """Lược phần phụ như (feat. ...), (Clean), - Radio Edit để tìm rộng hơn."""
    cleaned = re.sub(
        r"\s*[\(\[](?:feat\.?|ft\.?|clean|radio edit|explicit|censored|edited|remaster(?:ed)?|official.*?)[^)\]]*[\)\]]",
        "",
        title,
        flags=re.IGNORECASE,
    )
    cleaned = re.sub(
        r"\s*-\s*(?:clean|radio edit|explicit|censored|remaster(?:ed)?).*$",
        "",
        cleaned,
        flags=re.IGNORECASE,
    )
    return cleaned.strip() or title


def clean_search_artist(artist):
    """Lấy nghệ sĩ chính nếu chuỗi chứa nhiều tên cách nhau bởi dấu phẩy hoặc feat."""
    cleaned = re.split(r"\s*(?:,|&|\bfeat\.?\b|\bft\.?\b|\bx\b)\s*", artist, maxsplit=1, flags=re.IGNORECASE)[0]
    return cleaned.strip() or artist


def is_censored_item(item):
    """Kiểm tra bản lyric có dấu hiệu Clean/Radio Edit hoặc bị che từ bằng dấu *."""
    synced = item.get("syncedLyrics") or ""
    meta = f"{item.get('trackName') or ''} {item.get('albumName') or ''}"
    return bool(CENSOR_RE.search(synced) or CLEAN_META_RE.search(meta))


def score_lyric_candidate(item, duration=0.0):
    """Chấm điểm bản lyric, ưu tiên khớp thời lượng và bản Explicit (không bị che)."""
    synced = item.get("syncedLyrics") or ""
    meta = f"{item.get('trackName') or ''} {item.get('albumName') or ''}"

    censored_hits = len(CENSOR_RE.findall(synced))
    is_clean_meta = bool(CLEAN_META_RE.search(meta))
    is_explicit_meta = bool(EXPLICIT_META_RE.search(meta))

    item_duration = item.get("duration")
    if duration > 0 and item_duration is not None:
        try:
            duration_diff = abs(float(item_duration) - duration)
        except (TypeError, ValueError):
            duration_diff = 999.0
    else:
        duration_diff = 0.0

    if duration <= 0 or duration_diff <= 5:
        duration_ok = 2
    elif duration_diff <= 15:
        duration_ok = 1
    else:
        duration_ok = 0

    line_count = len(SYNCED_LINE_RE.findall(synced))

    if PREFER_EXPLICIT:
        return (
            duration_ok,
            1 if not is_clean_meta else 0,
            1 if censored_hits == 0 else 0,
            -censored_hits,
            1 if is_explicit_meta else 0,
            -duration_diff,
            line_count,
        )

    return (duration_ok, -duration_diff, line_count)


def _fetch_lrclib_candidates(params):
    response = requests.get(
        "https://lrclib.net/api/search",
        params=params,
        timeout=10,
    )
    response.raise_for_status()
    data = response.json()
    if not isinstance(data, list):
        return []
    return [item for item in data if item.get("syncedLyrics")]


def parse_lrc(synced):
    """Đổi chuỗi LRC thành danh sách (giây, câu), tự chèn khúc đệm."""
    lines = sorted(
        ((int(m) * 60 + float(sec), text.strip())
         for m, sec, text in SYNCED_LINE_RE.findall(synced)
         # bỏ dòng ghi công của NetEase
         if not re.match(r"\s*(作词|作曲|编曲|制作人)\s*[:：]", text)),
        key=lambda item: item[0],
    )
    result = []
    for index, (start, text) in enumerate(lines):
        result.append((start, text))
        if text and index + 1 < len(lines) and lines[index + 1][0] - start >= INTERLUDE_GAP:
            result.append((start + INTERLUDE_AFTER, ""))
    groups = merge_lyrics(result)
    # bỏ các dòng trống quá ngắn: chúng tốn lượt gửi và làm câu sau bị trễ
    kept = []
    for index, (start, text) in enumerate(groups):
        if not text and index + 1 < len(groups):
            previous = kept[-1][0] if kept else 0.0
            if start - previous < MERGE_GAP or groups[index + 1][0] - start < MERGE_GAP:
                continue
        kept.append((start, text))
    return kept


def read_offset():
    """Chỉnh sync khi đang chạy: ghi số giây vào offset.txt (dương = hiện sớm hơn)."""
    try:
        return float(read_text(BASE_DIR / "offset.txt").strip().replace(",", "."))
    except ValueError:
        return 0.0


def safe_name(title, artist):
    return re.sub(r'[\\/:*?"<>|]', "_", f"{title} - {artist}")[:120]


def read_text(path):
    try:
        return path.read_text(encoding="utf-8-sig")
    except (OSError, UnicodeError):
        return ""


def search_netease(title, artist, duration):
    if syncedlyrics is None:
        return ""
    try:
        synced = syncedlyrics.search(
            f"{clean_search_title(title)} {clean_search_artist(artist)}",
            synced_only=True,
            providers=["NetEase"],
        ) or ""
    except Exception as error:  # thư viện ngoài có thể ném nhiều loại lỗi
        print("Lỗi NetEase:", error)
        return ""
    times = [int(m) * 60 + float(sec) for m, sec, _ in SYNCED_LINE_RE.findall(synced)]
    # lời dài hơn hẳn bài hát thì gần như chắc là nhầm bản
    if not times or (duration > 0 and max(times) > duration + 5):
        return ""
    return synced


def get_lyrics(title, artist, duration=0.0):
    """Thứ tự: file .lrc của bạn, cache, LRCLIB, NetEase."""
    name = safe_name(title, artist)
    local = read_text(LOCAL_DIR / f"{name}.lrc")
    if local:
        return parse_lrc(local)

    # thêm thời lượng để bản remix/live không dùng chung cache
    key = f"{title}|{artist}|{round(duration)}"
    if key in MEMORY_CACHE:
        return parse_lrc(MEMORY_CACHE[key])
    cache_file = CACHE_DIR / (hashlib.sha1(key.encode()).hexdigest() + ".json")
    try:
        synced = json.loads(read_text(cache_file))["synced"]
    except (ValueError, KeyError, TypeError):
        synced = ""

    if not synced:
        synced = search_lrclib(title, artist, duration)
        if not synced:  # NetEase chỉ dùng khi LRCLIB không có: mốc giờ hay lệch
            synced = search_netease(title, artist, duration)
        if not synced:
            return []  # không cache thất bại, lần sau tìm lại
        try:
            CACHE_DIR.mkdir(exist_ok=True)
            cache_file.write_text(
                json.dumps({"song": name, "synced": synced}, ensure_ascii=False),
                encoding="utf-8",
            )
        except OSError as error:
            print("Không ghi được cache:", error)

    MEMORY_CACHE[key] = synced
    return parse_lrc(synced)


def search_lrclib(title, artist, duration=0.0):
    """Trả về chuỗi LRC tốt nhất trên LRCLIB, rỗng nếu không có."""
    candidates = []
    seen = set()

    def add_items(items):
        for item in items:
            key = item.get("id") or (
                item.get("trackName"),
                item.get("albumName"),
                item.get("duration"),
                item.get("syncedLyrics"),
            )
            if key not in seen:
                seen.add(key)
                candidates.append(item)

    try:
        add_items(
            _fetch_lrclib_candidates({"track_name": title, "artist_name": artist})
        )

        need_fallback = not candidates or (
            PREFER_EXPLICIT and all(is_censored_item(item) for item in candidates)
        )
        if need_fallback:
            clean_title = clean_search_title(title)
            clean_artist = clean_search_artist(artist)
            if (clean_title, clean_artist) != (title, artist):
                add_items(
                    _fetch_lrclib_candidates(
                        {"track_name": clean_title, "artist_name": clean_artist}
                    )
                )

            if not candidates or (
                PREFER_EXPLICIT and all(is_censored_item(item) for item in candidates)
            ):
                add_items(
                    _fetch_lrclib_candidates({"q": f"{clean_title} {clean_artist}".strip()})
                )

        if not candidates:
            return ""

        best = max(candidates, key=lambda item: score_lyric_candidate(item, duration))
        if PREFER_EXPLICIT and is_censored_item(best):
            print(f"Lưu ý: LRCLIB chỉ có bản có thể bị che cho '{title} - {artist}'.")

        return best["syncedLyrics"]

    except (requests.RequestException, ValueError) as error:
        print("Lỗi lấy lyric:", error)

    return ""


def detect_windows_source(app_id):
    """Nhận diện Spotify hoặc Apple Music từ SourceAppUserModelId trên Windows."""
    app_id = (app_id or "").lower()
    if "spotify" in app_id:
        return "Spotify"
    if "applemusic" in app_id:
        return "Apple Music"
    return None


def pick_windows_session(manager):
    """Chọn phiên đang phát từ Spotify hoặc Apple Music trên Windows."""
    candidates = []
    current = manager.get_current_session()
    if current:
        candidates.append(current)
    candidates.extend(manager.get_sessions())

    for session in candidates:
        source = detect_windows_source(session.source_app_user_model_id)
        if not source:
            continue

        playback = session.get_playback_info()
        if playback and playback.playback_status == 4:
            return session, source

    return None, None


def now_playing_mac():
    """Đọc bài đang phát từ Spotify hoặc Apple Music trên macOS."""
    for app in ("Spotify", "Music"):
        # Chỉ hỏi app đang mở, tránh AppleScript tự bật app.
        if subprocess.run(
            ["pgrep", "-x", app], capture_output=True
        ).returncode != 0:
            continue

        script = f'''tell application "{app}"
            if player state is playing then
                return (name of current track) & linefeed & (artist of current track) & linefeed & (player position as text) & linefeed & (duration of current track as text)
            end if
        end tell'''

        proc = subprocess.run(
            ["osascript", "-e", script],
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            continue

        result = proc.stdout.rstrip("\r\n")
        if result:
            parts = result.split("\n")
            if len(parts) != 4:
                continue

            title, artist, position_text, duration_text = (
                part.strip() for part in parts
            )
            try:
                position = float(position_text.replace(",", "."))
                duration = float(duration_text.replace(",", "."))
            except ValueError:
                continue

            if app == "Spotify":
                duration /= 1000

            source = "Apple Music" if app == "Music" else "Spotify"
            return (
                title,
                artist,
                max(0.0, position),
                max(0.0, duration),
                source,
            )

    return None


async def now_playing(manager):
    if MAC:
        return await asyncio.to_thread(now_playing_mac)

    session, source = pick_windows_session(manager)
    if not session:
        return None

    properties = await session.try_get_media_properties_async()
    if not properties or not properties.title:
        return None

    timeline = session.get_timeline_properties()
    duration = max(0.0, timeline.end_time.total_seconds())

    # Windows cập nhật vị trí không liên tục nên cộng thời gian đã trôi qua.
    position = timeline.position.total_seconds()
    last_updated = timeline.last_updated_time
    if last_updated and last_updated.year >= 2000:
        position += (
            datetime.now(timezone.utc) - last_updated
        ).total_seconds()

    position = max(0.0, position)
    if duration > 0:
        position = min(position, duration)

    return (
        properties.title,
        properties.artist or "",
        position,
        duration,
        source,
    )


def get_current_lyric(lyrics, position):
    """Trả về cụm lyric hiện tại; None nếu vẫn đang nhạc dạo/chưa có lyric."""
    current_index = -1
    for index, (timestamp, _text) in enumerate(lyrics):
        if timestamp <= position + LEAD:
            current_index = index
        else:
            break

    if current_index < 0:
        return None

    lyric = lyrics[current_index][1]
    return lyric or None


async def connect_discord():
    """Chờ tới khi nối được với Discord."""
    warned = False
    while True:
        try:
            rpc = AioPresence(CLIENT_ID)
            await rpc.connect()
            print("Đã kết nối Discord.")
            return rpc
        except Exception as error:
            if not warned:
                print(f"Chưa kết nối được Discord ({error}), sẽ thử lại mỗi 5 giây.")
                warned = True
            await asyncio.sleep(5)


async def main():
    if not (MAC or WIN):
        raise RuntimeError("Chỉ hỗ trợ Windows và macOS.")

    rpc = await connect_discord()

    manager = None if MAC else await Manager.request_async()
    current_song = None
    lyrics = []
    has_lyrics = False
    shown_key = None
    sent_times = []

    while True:
        await asyncio.sleep(POLL_INTERVAL)
        now = await now_playing(manager)

        if not now or not now[0]:
            if shown_key is not None:
                try:
                    await rpc.clear()
                except Exception:
                    rpc = await connect_discord()
                shown_key = None
            current_song = None
            has_lyrics = False
            continue

        title, artist, position, duration, source = now
        song_key = (title, artist)

        if song_key != current_song:
            current_song = song_key
            lyrics = await asyncio.to_thread(get_lyrics, title, artist, duration)
            lyric_count = sum(1 for _ts, text in lyrics if text)
            has_lyrics = lyric_count > 0
            print(f"{title} - {artist}: {lyric_count} cụm lyric")
            continue  # tải lyric mất vài giây, đọc lại vị trí mới rồi mới gửi

        lyric_line = get_current_lyric(lyrics, position + read_offset())
        song_text = f"{title} - {artist}" if artist else title
        label = f"Listening to {source}"[:32]

        hover = f"Maple đang nghe trên {source}"

        key = (song_key, lyric_line, label)

        # Dọn lịch sử cập nhật cũ.
        current_time = time.time()
        sent_times = [
            timestamp
            for timestamp in sent_times
            if current_time - timestamp < RATE_WINDOW
        ]

        can_update = (
            key != shown_key
            and len(sent_times) < MAX_UPDATES
            and (
                not sent_times
                or current_time - sent_times[-1] >= MIN_UPDATE_INTERVAL
            )
        )

        if not can_update:
            continue

        # Nhạc dạo / đoạn đệm: dòng 1 là tên bài - nghệ sĩ, dòng 2 hiện nhạc dạo (nếu bài có lyric đồng bộ).
        # Khi hết đệm / có lyric: dòng 1 là lyric, dòng 2 là tên bài - nghệ sĩ.
        if lyric_line:
            details = lyric_line[:MAX_TEXT_LEN]
            state = song_text[:MAX_TEXT_LEN]
        else:
            details = song_text[:MAX_TEXT_LEN]
            state = INSTRUMENTAL_TEXT[:MAX_TEXT_LEN] if has_lyrics else None

        query = quote(f"{title} {artist}".strip())
        url = (
            f"https://music.apple.com/us/search?term={query}"
            if source == "Apple Music"
            else f"https://open.spotify.com/search/{query}"
        )

        # Discord không cho dùng nút link và nút Join cùng lúc.
        extra = (
            {
                "party_id": "maplyric-party",
                "party_size": [1, 6],
                "join": "maplyric-join",
            }
            if JOIN
            else {"buttons": [{"label": label, "url": url[:512]}]}
        )

        try:
            await rpc.update(
                **extra,
                activity_type=ActivityType.LISTENING,
                status_display_type=StatusDisplayType.DETAILS,
                details=details,
                state=state,
                large_image="logo",
                small_image="applemusic" if source == "Apple Music" else "spotify",
                small_text=hover[:MAX_TEXT_LEN],
                name="MapLyric",
                start=int(current_time - position),
                end=int(current_time - position + duration) if duration > 0 else None,
            )
        except Exception as error:
            print("Mất kết nối Discord:", error)
            await asyncio.sleep(5)
            rpc = await connect_discord()
            shown_key = None
            continue

        shown_key = key
        sent_times.append(current_time)


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print("\nMapLyric đã dừng.")