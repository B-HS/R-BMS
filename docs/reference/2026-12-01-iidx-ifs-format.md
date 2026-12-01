# beatmania IIDX(LDJ) IFS 그래픽 컨테이너 포맷 조사

> **개인 사용 한정.** 다룬 대상은 Konami/베마니 아케이드 자산이다. 이 문서와 산출물은 사용자 개인 환경에서만 쓰고 재배포하지 않는다.

최종 갱신 2026-12-01 · 조사 주체: pen(workflow A, `iidx-ifs-format` doc-pen 1차 조사 + 메인 실측 검증) · 대상: LDJ `2026081900`(beatmania IIDX, spice2x `-iidxtdj`) 로컬 덤프 `/Users/hyunseokbyun/Downloads/LDJ-010-2026081900/contents/data`

## 1. 결론 요약

1. `.ifs`는 **암호화되지 않은 AVS2 아카이브**다. 헤더·manifest·본문 모두 평문(또는 LZ77 압축)이며 게임 내장 키가 필요 없다.
2. 추출 도구는 **`mon/ifstools`**(Python, MIT)로 충분하다. LDJ 최신 세대까지 지원하고 텍스처를 PNG로 바로 변환한다. 사용자 저장소 `custominfinitas`에서 같은 도구로 INFINITAS IFS를 추출한 선행 사례가 있다(`custominfinitas/docs/IFS.md`, ifstools 3.2 + Pillow 13 + numpy, Python 3.14).
3. 압축 코덱 `avslz` = **BE u32 원본 크기 + BE u32 압축 크기 + LZ77 스트림**(간혹 8바이트 헤더가 파일 끝으로 가는 변형). ifstools가 디코딩을 내장한다.
4. 텍스처는 DDS 헤더 없이 **raw 블록**으로 저장되고, `tex/texturelist.xml`(KBinXML)이 이름·포맷·좌표를 관리한다. 포맷 문자열: `argb8888rev`(BGRA), `argb4444`, `dxt1`, `dxt5`.

## 2. 헤더 레이아웃(모두 big-endian)

출처: `mon/ifstools` `ifs.py`(master, 최종 push 2026-10-26, 확인 2026-12-01) · 로컬 실측(title_j.ifs 등 6종)과 일치.

| 오프셋 | 크기 | 내용 | 실측 예(title_j) |
| --- | --- | --- | --- |
| 0x00 | u32 | 매직 `0x6CAD8F89`(디스크 바이트 `6C AD 8F 89`) | 일치 |
| 0x04 | u16 | flags | `0x0003` = ManifestHasTimestamps\|HasMD5 |
| 0x06 | u16 | flags 의 NOT(`flags ^ 0xFFFF`, 자기 검증) | `0xFFFC` 일치 |
| 0x08 | u32 | packed unix 타임스탬프 | `0x669903DF`(2024-07-18) |
| 0x0C | u32 | manifest 전개 크기 | `0x510` = 1296 B |
| 0x10 | u32 | `manifest_end` = 데이터 영역 시작 오프셋 | `0x130` |
| 0x14 | 16 B | flags에 HasMD5면 manifest MD5 | 가변 12B+는 manifest 시작과 겹쳐 보임(파싱은 ifstools 정본) |
| 0x24 | ~ | **manifest**(KBinXML 바이너리 XML. `0xA0` 시그니처, `0x42` 압축/`0x45` 비압축, 인코딩 id+NOT, u32 노드 섹션 길이, sixbit 압축 노드명 스트림) | `A0 42 00 FF ...` 상수부 = 이 구조 때문 |

flags 비트: `1` ManifestHasTimestamps, `2` HasMD5, `4` UncompressedManifest. 데이터 영역은 파일마다 16바이트 정렬 zero-padding.

INFINITAS(PC)의 `.ifs`는 같은 매직에 flags `0x0007`(UncompressedManifest 포함)로 실질 평문이고, LDJ 아케이드는 `0x0003`이다. 세대가 달라져도 컨테이너는 같다.

## 3. manifest(KBinXML)와 데이터 영역

- manifest는 파일 노드/폴더 노드 트리. 파일 노드 속성은 `(offset, size)` 또는 `(offset, size, timestamp)`. 특수 노드 `_info_`(데이터 MD5/size), `_super_`(부모 IFS 참조+MD5 — 슈퍼 IFS 체이닝), 파일 안 `<i>` 백레퍼런스.
- 노드명 이스케이프: `' '→_A $→B +→_C -→_D .→_E :→_F @→_G ~→_H __→__`, 숫자 시작은 `_` 접두.
- 데이터 영역은 `manifest_end`부터 파일들이 이어붙은 바이트 열. 로컬에서 파일 끝 무렵에 평문으로 보이던 `avslz`/`argb8888rev`/`tex000`/`nearest`/`clamp` 문자열은 **`tex/texturelist.xml` 파일 본체**다(manifest가 아니라).
- `texturelist.xml`(KBinXML, 루트 `compress='avslz'`)이 `<tex name format>`(캔버스 텍스처) + `<image name imgrect uvrect>`(사각 크롭; **좌표값은 2배 저장이라 실제 좌표는 ÷2**) + `<size>`(캔버스)로 해시 파일명을 실명 텍스처로 매핑한다.

## 4. avslz 압축

- 레이아웃: `u32BE 원본 크기`, `u32BE 압축 크기`, LZ77 스트림. 변형: 8바이트 헤더가 파일 끝에 있는 경우(ifstools가 모두 처리).
- 구현: ifstools의 `rust/lz77.rs`와 폴백 `_lz77_py.py`. 직접 구현할 일은 없었다.
- LZ77 리터럴 런이 원시 바이트로 들어가서, 압축 스트림을 hexdump하면 픽셀처럼 반복되는 구간(`00 4f 00 4f …`)이 보인다. 암호가 아니다.

## 5. 추출 도구와 사용법(검증됨)

```python
# uv venv --python 3.14 && uv pip install ifstools pillow numpy
from ifstools import IFS
IFS("0/title_j.ifs").extract(path="out/title_j", progress=False,
                             tex_only=False, extract_manifest=True, rename_dupes=True)
# → out/title_j/tex/*.png, tex/texturelist.xml, ifs_manifest.xml, version.xml
```

- 로컬 검증(2026-12-01): ifstools(uv 설치)로 `title_j.ifs` → `tex/paseli_on.png` 등 3장 + manifest 추출 성공. `0/`, `1/` UI ifs 535개 전수 추출을 같은 코드로 돌렸다(`temp/ldj/extract_all.py`).
- `mon/ifstools` — https://github.com/mon/ifstools (Python, MIT, push 2026-10-26). `pip install ifstools`. 텍스처→PNG, `--extract-manifest`, 재압축 repack, super IFS, eacloud music ifs 지원.
- `mon/ifs_layeredfs` — https://github.com/mon/ifs_layeredfs : 런타임에 PNG로 IFS 텍스처를 교체하는 레이어드팩. "Beatmania IIDX 15 DJ Troopers~최신" 지원 명시, spice2x에서는 `-k ifs_hook.dll` 로 로드. **게임 화면 자체를 바꾸려면 이쪽이 정석**이고, R-BMS 스킨 제작에는 추출만 쓰면 된다.
- `DragonMinded/bemaniutils`(user의 `custominfinitas/tools/bemaniutils`에 사본) — 구형 IFS용. LDJ에서는 ifstools가 정본.
- spice2x에는 텍스처 덤프 기능이 **없다**(2026-11-30 main 기준: graphics.h/cpp에 스크린샷/캡처 API만, d3d9_texture.cpp는 vtable 래퍼, 위키에 덤프 문서 없음 — 확인 2026-12-01). 대안은 (a) `-avsverbose`로 게임이 여는 IFS 경로 추적(issue #220에 `/data/graphic//0/mdata.ifs` 실례), (b) `-api/-apistream` 화면 캡처, (c) 교체는 ifs_layeredfs.

## 6. 경로·명명 규칙

| 항목 | 내용 | 근거 |
| --- | --- | --- |
| 모델 문자열 | `LDJ:<지역>:<spec>:<dest>:<rev>`, 지역 J=일본·A=아시아·K=한국. 본 덤프는 `LDJ:J:D:A:2026081900` | bemaniwiki IIDX 25 절, tcrf LDJ 표기(확인 2026-12-01) |
| 언어 접미사 | 무접미사=공통/기본(일본어 캐비닛 기준), `_j`=일본어, `_a`=영어/아시아, `_k`=한국어 | 게임 내 `data/info/*/sub_customize.xml` 의 `pack/jaJP/enUS/koKR` 매핑(실측) + `custominfinitas/docs/IFS.md` 의 추출물 대조 확인 |
| `graphic/0` vs `graphic/1` | 0=베이스 세트, 1=확장·갱신 세트(`badge_old_32`, `gmframe33_om`, `event2*`, `stepup_j` 등 신버전 자산이 1에만 존재). 공개 1차 출처는 없고 실측 대조 결론 | 로컬 diff + `sub_customize.xml` 의 `/1/...` 참조(bm2dx.dll 문자열도 `/1/common_j.ifs` 순으로 로드) |
| 번호 ifs(`02005.ifs`) | 곡(테이블 id) 연결 그래픽. 통설 수준이며 공개 1차 출처 미발견 | 미검증 표기 유지 |
| 사운드 | `data/sound/**/*.sd9`는 평문 SD9 헤더(`53 44 39 00`). SE 1,847개 | 로컬 실측 |
| 폰트 | `data/font/` 의 ttc/otf/ttf 17종(commadorwide, DF 고딕 계열, popmix 등). `0000.bin`은 ttcf 컨테이너 | 로컬 실측 |

## 7. LDJ 덤프 인벤토리(2026-12-01 실측)

- `data/graphic/0` 276개, `data/graphic/1` 259개 UI ifs(합 4.7GB), 번호 ifs 3870개(곡 그래픽)
- `data/sound` 번호 ifs 1670개 + `system/0,1` sd9 1,847개 · `data/movie` mp4 1,136개 · `data/font` 17종
- 인벤토리 JSON: `temp/ldj/inventory.json` · 추출 로그: `temp/ldj/extract.log`

## 8. 남은 위험·미검증

- `graphic/0/1` 선택 기준, 번호 ifs=music id, 접미사 선택 로직은 게임 바이너리 디컴파일로 확증하지 않았다(추출물·XML·문자열 대조 기반).
- 구 IFS 포맷 해설(kivikakk.ee 2014)은 봇 차단으로 미확인. 이 문서는 현행 ifstools 소스를 정본으로 삼는다.
