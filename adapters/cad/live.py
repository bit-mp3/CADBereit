"""Small extensions for the live AutoCAD backend. Preserve the server's input guards."""
import os
import time
import uuid


def install():
    from backends import com_backend as com

    # An automated test can pin a dedicated AutoCAD instance. Never start or
    # switch to a different application when the given window goes away.
    expected = os.environ.get("CADBEREIT_CAD_HWND")
    if expected:
        def pinned():
            app = com._COM_STATE.get("app")
            if app is None:
                app = com.win32com.client.GetActiveObject("AutoCAD.Application")
            if str(app.HWND) != expected:
                raise RuntimeError("The AutoCAD instance changed")
            com._COM_STATE["app"] = app
            return app
        com._acad_app = pinned

    base_measure = com.ComBackend.entity_measure

    async def entity_measure(self, handle, flatten_tolerance=0.001):
        def read_solid():
            ent = com._acad_doc().HandleToObject(str(handle))
            if ent.ObjectName != "AcDb3dSolid":
                return None
            try:
                area = float(ent.Area)
            except (AttributeError, *com._COM_ERROR):
                area = None
            return dict(handle=str(handle), type=ent.ObjectName, volume=float(ent.Volume),
                        area=area, area_available=area is not None, perimeter=None,
                        closed=True, assumed_closed=False, method="activex_volume",
                        exact=True, flatten_tolerance=None, backend="com",
                        self_intersecting=None, perimeter_exact=False, loop_count=None)
        result = await self._run(read_solid)
        if result is not None:
            return result
        return await base_measure(self, handle, flatten_tolerance)

    async def system_run_lisp(self, expression):
        # The server still calls sanitize_lisp before invoking this method.
        # Avoid scanning every entity twice just to evaluate a scalar.
        def evaluate():
            doc = com._acad_doc()
            if int(doc.GetVariable("CMDACTIVE")):
                raise RuntimeError("An AutoCAD command is active")
            old = doc.GetVariable("USERS1")
            marker = uuid.uuid4().hex
            doc.SetVariable("USERS1", marker)
            try:
                doc.SendCommand(f'(vl-load-com)(setvar "USERS1" (vl-princ-to-string (progn {expression})))\n')
                until = time.monotonic() + 8
                while int(doc.GetVariable("CMDACTIVE")):
                    if time.monotonic() >= until:
                        raise RuntimeError("AutoCAD still busy. Inspect the active document before retrying.")
                    time.sleep(.05)
                result = doc.GetVariable("USERS1")
                if result == marker:
                    raise RuntimeError("AutoLISP returned no result. Check the drawing before retrying.")
                return dict(ok=True, expression=expression, result=str(result) if result else "nil")
            finally:
                doc.SetVariable("USERS1", old)
        return await self._run(evaluate)

    def hidden_window(doc, x1, y1, x2, y2, margin=1.):
        if not doc.GetVariable("TILEMODE") or abs(doc.GetVariable("VIEWTWIST")) > 1e-8:
            raise RuntimeError("Hidden zoom needs a model-space top view")
        view = doc.ActiveViewport
        if any(abs(x-y)>1e-8 for x,y in zip(view.Direction,(0.,0.,1.))):
            raise RuntimeError("Hidden zoom needs a model-space top view")
        w, h = doc.GetVariable("SCREENSIZE")[:2]
        aspect = w/h if w>0 and h>0 else view.Width/view.Height
        height = margin*max(abs(y2-y1),abs(x2-x1)/aspect)
        if not 0 < height < 1e18:
            raise ValueError("Invalid zoom bounds")
        target = [(x1+x2)*.5, (y1+y2)*.5]
        for _ in range(2):
            view.Height = height
            view.Width = height*aspect
            view.Center = com.win32com.client.VARIANT(com.pythoncom.VT_ARRAY|com.pythoncom.VT_R8,target)
            doc.ActiveViewport = view
            doc.Regen(0)
            center = doc.GetVariable("VIEWCTR")
            delta = [(x1+x2)*.5-center[0],(y1+y2)*.5-center[1]]
            if max(map(abs,delta)) < height*1e-5:
                break
            target = [x+y for x,y in zip(target,delta)]
        return {"ok": True, "height": float(doc.GetVariable("VIEWSIZE")), "center": list(center)}

    async def zoom_window(self, x1, y1, x2, y2):
        def zoom():
            doc = com._acad_doc()
            app = com._acad_app()
            if not app.Visible:
                return hidden_window(doc,x1,y1,x2,y2)
            app.ZoomWindow(com._apoint(x1,y1),com._apoint(x2,y2))
            return {"ok": True}
        return await self._run(zoom)

    async def zoom_extents(self):
        def zoom():
            doc = com._acad_doc()
            app = com._acad_app()
            if not app.Visible:
                doc.Regen(0)
                lo, hi = doc.GetVariable("EXTMIN"), doc.GetVariable("EXTMAX")
                return hidden_window(doc,lo[0],lo[1],hi[0],hi[1],1.05)
            app.ZoomExtents()
            # AutoCAD can reject property reads while animating the view.
            # Wait on the same tab, never repeat ZoomExtents on a different one.
            for _ in range(40):
                time.sleep(.08)
                try:
                    if app.GetAcadState().IsQuiescent and doc.GetVariable("VIEWSIZE") > 0:
                        doc.Regen(0)
                        return {"ok": True}
                except (AttributeError, *com._COM_ERROR):
                    continue
            raise RuntimeError("Zoom sent, AutoCAD did not confirm regeneration")
        return await self._run(zoom)

    com.ComBackend.view_zoom_window = zoom_window
    com.ComBackend.view_zoom_extents = zoom_extents
    com.ComBackend.entity_measure = entity_measure
    com.ComBackend.system_run_lisp = system_run_lisp
