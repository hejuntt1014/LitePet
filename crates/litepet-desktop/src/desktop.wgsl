struct Pixel {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) dist: vec4f,
    @location(3) style: vec4f,
    @location(4) end: vec4f,
    @location(5) grad: vec4f,
}
@group(0) @binding(0) var art: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@vertex fn vertex(@location(0) xy:vec4f,@location(1) color:vec4f,@location(2) dist:vec4f,
    @location(3) style:vec4f,@location(4) end:vec4f,@location(5) grad:vec4f)->Pixel {
    return Pixel(vec4f(xy.xy,0.,1.),xy.zw,color,dist,style,end,grad);
}
@fragment fn fragment(p:Pixel)->@location(0) vec4f {
    if p.style.w>2.5 {
        let size=vec2f(textureDimensions(art));
        let q=abs(p.dist.xy)-p.dist.zw+p.style.x;
        let d=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-p.style.x;
        let n=select(select(vec2f(0.,1.),vec2f(1.,0.),q.x>q.y),max(q,vec2f(0.))/max(0.001,length(max(q,vec2f(0.)))),max(q.x,q.y)>0.);
        let t=clamp(1.+d/26.,0.,1.);
        let offset=-sign(p.dist.xy)*n*(1.-sqrt(max(0.,1.-t*t)))*p.style.z*0.43;
        let uv=(p.position.xy+offset)/size;
        var sampleColor=textureSampleLevel(art,linear_sampler,uv,0.).rgb;
        if p.style.y>0.01 {
            var acc=sampleColor*2.;
            for(var i=0;i<16;i++){
                let a=f32(i)*2.39996;
                let step=vec2f(cos(a),sin(a))*sqrt((f32(i)+0.5)/16.)*p.style.y*1.6;
                acc+=textureSampleLevel(art,linear_sampler,uv+step/size,0.).rgb;
            }
            sampleColor=acc/18.;
        }
        let shine=0.09*p.color.a*pow(t,3.)*(1.-p.uv.y);
        return vec4f(mix(sampleColor,p.color.rgb,p.color.a)+shine,clamp(0.5-d,0.,1.));
    }
    if p.style.w>1.5 {return textureSampleLevel(art,linear_sampler,p.uv,0.) * p.color;}
    let t=clamp((dot(p.dist.xy,p.grad.xy)+0.5-p.grad.z)/max(0.00001,p.grad.w-p.grad.z),0.,1.);
    let col=mix(p.color,p.end,t);
    if p.style.w<0.5 {return col;}
    let q=abs(p.dist.xy)-p.dist.zw+p.style.x;
    let d=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-p.style.x;
    let feather=max(0.001,fwidth(d));
    var coverage=1.;
    if p.style.z>0. {
        let sigma=p.style.z*0.5;
        coverage=0.5-0.5*tanh(0.8*d/max(0.01,sigma));
    } else if p.style.x>0. || p.style.y>0. {
        coverage=clamp(0.5-d/feather,0.,1.);
        if p.style.y>0. {coverage*=clamp(0.5+(d+p.style.y)/feather,0.,1.);}
    }
    return vec4f(col.rgb,col.a*coverage);
}
