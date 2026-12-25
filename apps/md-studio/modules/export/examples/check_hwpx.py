# 손 확인용: 우리가 지은 .hwpx 를 원본 엔진(sc_rhwp.dll, rhwp)이 다시 읽어 쪽 수·글·PDF 렌더를 내는지 본다.
# 쓰는 법: python check_hwpx.py out.hwpx  (DLL 경로는 SC_RHWP 환경 변수 또는 E:\SmartWorks\LIB\dll\sc_rhwp.dll, PyMuPDF 가 있으면 PNG 도)
import ctypes, sys, os, tempfile, glob
d = ctypes.CDLL(os.environ.get("SC_RHWP", r"E:\SmartWorks\LIB\dll\sc_rhwp.dll"))
V=ctypes.c_void_p;C=ctypes.c_char_p
d.rhwp_doc_open.restype=V; d.rhwp_doc_open.argtypes=[C]
d.rhwp_doc_page_count.restype=ctypes.c_int; d.rhwp_doc_page_count.argtypes=[V]
d.rhwp_export_text.restype=V; d.rhwp_export_text.argtypes=[C,C,ctypes.c_int]
d.rhwp_doc_save_hwp.restype=V; d.rhwp_doc_save_hwp.argtypes=[V,C]
doc=d.rhwp_doc_open(sys.argv[1].encode())
print("open:", bool(doc), "pages:", d.rhwp_doc_page_count(V(doc)) if doc else None)
out=tempfile.mkdtemp()
r=d.rhwp_export_text(sys.argv[1].encode(), out.encode(), -1)
print(ctypes.cast(r,C).value.decode()[:300])
for f in glob.glob(out+"/*"): sys.stdout.buffer.write(open(f,encoding='utf-8').read()[:900].encode('utf-8'))
d.rhwp_doc_export_pdf.restype=V
d.rhwp_doc_export_pdf.argtypes=[V,ctypes.POINTER(ctypes.c_void_p),ctypes.POINTER(ctypes.c_size_t)]
p=ctypes.c_void_p(); n=ctypes.c_size_t()
r=d.rhwp_doc_export_pdf(V(doc),ctypes.byref(p),ctypes.byref(n))
print(ctypes.cast(r,C).value.decode()[:200])
if p.value:
    data=ctypes.string_at(p.value,n.value); open(sys.argv[1]+".pdf","wb").write(data)
    import pymupdf; dd=pymupdf.open(sys.argv[1]+".pdf"); dd[0].get_pixmap(dpi=80).save(sys.argv[1]+".png")
