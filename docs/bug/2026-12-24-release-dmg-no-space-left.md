# 릴리스의 dmg 생성이 "No space left on device" 로 실패함

최종 갱신 2026-12-24 · 상태: 수리함

## 대상 파일

- `.github/workflows/release.yml`(`build-macos` 의 "Make the disk image")

## 증상

v1.0.4 실행(run 51579957837)의 첫 시도와 두 번째 시도가 같은 단계에서 멈췄다. 앱의 서명과 공증은 통과한 뒤였다. 세 번째 시도는 바뀐 것 없이 통과해 draft 가 만들어졌다.

```
hdiutil: create failed - No space left on device
could not access /Volumes/R-BMS/R-BMS.app/Contents/MacOS/rbms-player - No space left on device
```

## 원인

러너의 디스크가 찬 것이 아니라, `hdiutil create -srcfolder` 가 스스로 잡는 이미지의 크기에 여유가 없어 파일을 옮기다 이미지가 찼다. 같은 파일로도 될 때와 안 될 때가 있다.

## 확인

v1.0.4 의 두 바이너리로 만든 앱(임시 서명)을 macos-latest(macos-26-arm64)에서 크기를 0~4096 KB 늘려 가며 열한 가지로 세 번씩 만들었다(run 51581893067).

| 방식 | 실패 |
| --- | --- |
| 크기를 주지 않음(이전) | 33번 중 16번 |
| 내용의 크기에 64 MB 를 더해 줌(지금) | 33번 중 0번 |

![33번씩 만든 결과](../assets/2026-12-24-release-dmg/runs.png)

크기를 준 이미지는 `hdiutil verify` 를 통과했고, 마운트한 앱이 원본과 같은 파일이며 서명 확인도 통과했다. 빈 부분은 압축돼 dmg 의 크기는 33.4 MB 에서 34.1 MB 로 늘었다.

## 수리

`-size` 로 내용의 크기에 64 MB 를 더한 값을 준다.
