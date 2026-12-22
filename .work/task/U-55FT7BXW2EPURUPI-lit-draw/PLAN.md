# Plan: bring the lit horde' in l:
        def walk(o):
            global t
            if isinstance(o,str):
                if '# Plan: bring the lit horde' in o: t=o
            elif isinstance(o,dict): [walk(v) for v in o.values()]
            elif isinstance(o,list): [walk(v) for v in o]
        walk(json.loads(l))
a=t.index('# Plan: bring the lit horde'); b=t.index('
